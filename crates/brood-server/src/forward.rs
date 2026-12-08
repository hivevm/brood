//! Forwarded ports: a connection of the host, carried by the call `Connect`, to a server inside
//! the container (API-forwards-held-by-daemon §3, §4).
//!
//! As the processes service does, the socket is served by plain threads, and it listens on no
//! port (API-server-relay-and-stop-byte §3).

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpStream};
use std::sync::mpsc as sync;
use std::time::Duration;

use brood_proto::v1::connect_input::Input;
use brood_proto::v1::{
    AcceptInput, ConnectInput, ConnectOutput, Datagram, DatagramInput, ListenEvent, datagram_input,
};
use tokio::sync::mpsc;
use tonic::{Status, Streaming};

/// How long a connection to a server inside the container may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// The stream of what the server inside the container sends, as the generated service returns
/// it.
pub type ConnectStream = tokio_stream::wrappers::ReceiverStream<Result<ConnectOutput, Status>>;

/// Connects to `127.0.0.1` at `port`, and to `::1` where that is refused (§4).
fn connect(port: u16) -> std::io::Result<TcpStream> {
    let v4 = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&v4, CONNECT_TIMEOUT).or_else(|first| {
        let v6 = SocketAddr::from((Ipv6Addr::LOCALHOST, port));
        TcpStream::connect_timeout(&v6, CONNECT_TIMEOUT).map_err(|_| first)
    })
}

/// Connects to the port of the client's first message and returns the stream of what the
/// server there sends.
pub(crate) async fn connect_call(
    mut input: Streaming<ConnectInput>,
) -> Result<ConnectStream, Status> {
    let port = match input.message().await? {
        Some(ConnectInput {
            input: Some(Input::Port(port)),
        }) => u16::try_from(port)
            .ok()
            .filter(|p| *p != 0)
            .ok_or_else(|| Status::invalid_argument(format!("{port} is no port")))?,
        _ => return Err(Status::invalid_argument("a connection starts with `port`")),
    };
    let socket = tokio::task::spawn_blocking(move || connect(port))
        .await
        .map_err(|e| Status::internal(e.to_string()))?
        .map_err(|e| {
            Status::unavailable(format!(
                "nothing in the Workspace answers on port {port}: {e}"
            ))
        })?;
    let (stream, feed) = join(socket)?;
    tokio::spawn(async move {
        loop {
            match input.message().await {
                Ok(Some(ConnectInput {
                    input: Some(Input::Data(data)),
                })) => {
                    if !feed.send(data) {
                        return;
                    }
                }
                // The client stopped sending: the socket's sending side shuts, the reading goes
                // on until the server inside closes.
                Ok(None) => return,
                // A cancelled call, or a message out of place: the connection ends both ways,
                // so that no thread waits on a socket nobody reads.
                _ => {
                    feed.abort();
                    return;
                }
            }
        }
    });
    Ok(stream)
}

/// What the client's end of a joined connection sends to the socket inside.
struct Feed {
    sent: sync::Sender<Vec<u8>>,
    aborting: TcpStream,
}

impl Feed {
    /// Sends `data` to the socket; `false` once it is gone.
    fn send(&self, data: Vec<u8>) -> bool {
        self.sent.send(data).is_ok()
    }

    /// Ends the connection both ways.
    fn abort(&self) {
        let _ = self.aborting.shutdown(Shutdown::Both);
    }
}

/// Joins `socket` to a call: what it sends becomes the call's stream, and what the returned
/// `Feed` is given goes to it. Dropping the `Feed` shuts the socket's sending side.
fn join(socket: TcpStream) -> Result<(ConnectStream, Feed), Status> {
    let reading = socket
        .try_clone()
        .map_err(|e| Status::internal(e.to_string()))?;
    let (output, stream) = mpsc::channel(64);
    std::thread::spawn(move || pump(reading, output));
    let (sent, received) = sync::channel::<Vec<u8>>();
    let aborting = socket
        .try_clone()
        .map_err(|e| Status::internal(e.to_string()))?;
    let mut writing = socket;
    std::thread::spawn(move || {
        for data in received {
            if writing.write_all(&data).is_err() {
                return;
            }
        }
        let _ = writing.shutdown(Shutdown::Write);
    });
    Ok((
        tokio_stream::wrappers::ReceiverStream::new(stream),
        Feed { sent, aborting },
    ))
}

/// The connections `Listen` accepted that no `Accept` took yet, by their id, each with the
/// `Listen` call it belongs to; and the ports those calls listen on.
#[derive(Default)]
pub struct Pending {
    next: std::sync::atomic::AtomicU64,
    sockets: std::sync::Mutex<std::collections::HashMap<u64, (u64, TcpStream)>>,
    /// The ports a `Listen` call listens on, and those it binds and may fail on, each with the
    /// number of calls.
    listening: std::sync::Mutex<std::collections::HashMap<u16, usize>>,
    binding: std::sync::Mutex<std::collections::HashMap<u16, usize>>,
}

/// The ports of the server's own `Listen` calls at one moment, which `WatchPorts` passes by
/// (SEC-host-ports-reachable-from-workspace §1).
#[derive(Default)]
pub(crate) struct Own {
    /// The ports a call listens on.
    pub listening: std::collections::BTreeSet<u16>,
    /// The ports a call binds, which are its own only where the bind succeeds.
    pub binding: std::collections::BTreeSet<u16>,
}

impl Own {
    /// Joins the ports of `other`, a moment later.
    pub(crate) fn join(mut self, other: Own) -> Own {
        self.listening.extend(other.listening);
        self.binding.extend(other.binding);
        self
    }
}

/// A port a `Listen` call binds or listens on, recorded until this drops.
pub(crate) struct Held {
    pending: std::sync::Arc<Pending>,
    port: u16,
    listening: bool,
}

impl Drop for Held {
    fn drop(&mut self) {
        let ports = if self.listening {
            &self.pending.listening
        } else {
            &self.pending.binding
        };
        let mut ports = ports.lock().unwrap();
        if let Some(count) = ports.get_mut(&self.port) {
            *count -= 1;
            if *count == 0 {
                ports.remove(&self.port);
            }
        }
    }
}

impl Pending {
    /// The ports of the `Listen` calls now (SEC-host-ports-reachable-from-workspace §1).
    pub(crate) fn own(&self) -> Own {
        // Binding is read before listening, as `listen_call` records listening before it forgets
        // binding: a port whose binding this misses is found listening.
        let binding = self.binding.lock().unwrap().keys().copied().collect();
        let listening = self.listening.lock().unwrap().keys().copied().collect();
        Own { listening, binding }
    }

    /// Records that a `Listen` call listens on `port`, until the guard drops.
    pub(crate) fn listen_on(self: &std::sync::Arc<Self>, port: u16) -> Held {
        self.hold(port, true)
    }

    /// Records that a `Listen` call binds `port`, until the guard drops.
    pub(crate) fn bind_on(self: &std::sync::Arc<Self>, port: u16) -> Held {
        self.hold(port, false)
    }

    fn hold(self: &std::sync::Arc<Self>, port: u16, listening: bool) -> Held {
        let ports = if listening {
            &self.listening
        } else {
            &self.binding
        };
        *ports.lock().unwrap().entry(port).or_default() += 1;
        Held {
            pending: std::sync::Arc::clone(self),
            port,
            listening,
        }
    }
}

/// The stream of the connections a `Listen` accepts, as the generated service returns it.
pub type ListenStream = tokio_stream::wrappers::ReceiverStream<Result<ListenEvent, Status>>;

/// Listens on `port` of the container's loopback and announces each connection
/// (SEC-host-ports-reachable-from-workspace §1).
pub(crate) async fn listen_call(
    port: u32,
    pending: std::sync::Arc<Pending>,
) -> Result<ListenStream, Status> {
    let port = u16::try_from(port)
        .ok()
        .filter(|p| *p != 0)
        .ok_or_else(|| Status::invalid_argument(format!("{port} is no port")))?;
    // Recorded before the bind, so that `WatchPorts` never finds the listener as a port of the
    // Workspace, and forgotten after the listeners on a failure
    // (SEC-host-ports-reachable-from-workspace §1).
    let binding = pending.bind_on(port);
    let v4 = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .map_err(|e| {
            Status::already_exists(format!("port {port} in the Workspace cannot listen: {e}"))
        })?;
    // `::1` too, where the container has it, since `localhost` is `::1` first for some clients.
    // A container without `::1` listens on `127.0.0.1` alone; a `::1` taken by another process
    // fails the call, since a client that tries `::1` first would reach that process.
    let v6 = match tokio::net::TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await {
        Ok(listener) => Some(listener),
        Err(e) if e.kind() == ErrorKind::AddrInUse => {
            return Err(Status::already_exists(format!(
                "port {port} in the Workspace cannot listen on ::1: {e}"
            )));
        }
        Err(_) => None,
    };
    let (output, stream) = mpsc::channel(16);
    let call = pending
        .next
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Listening is recorded before binding is forgotten, so that no moment finds neither.
    let listening = pending.listen_on(port);
    drop(binding);
    tokio::spawn(async move {
        let accept_v6 = async |listener: &Option<tokio::net::TcpListener>| match listener {
            Some(listener) => listener.accept().await,
            None => std::future::pending().await,
        };
        loop {
            let accepted = tokio::select! {
                accepted = v4.accept() => accepted,
                accepted = accept_v6(&v6) => accepted,
                () = output.closed() => break,
            };
            let Ok((socket, _)) = accepted else {
                // Out of descriptors, for one: the next accept waits a moment.
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            };
            let Ok(socket) = socket.into_std().and_then(|s| {
                s.set_nonblocking(false)?;
                Ok(s)
            }) else {
                continue;
            };
            let id = pending
                .next
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            pending.sockets.lock().unwrap().insert(id, (call, socket));
            if output
                .send(Ok(ListenEvent { connection: id }))
                .await
                .is_err()
            {
                break;
            }
        }
        // The call ended: the listeners close, and so do the connections nobody took. The port
        // is forgotten only after its listeners closed.
        drop(v4);
        drop(v6);
        pending
            .sockets
            .lock()
            .unwrap()
            .retain(|_, (owner, socket)| {
                let mine = *owner == call;
                if mine {
                    let _ = socket.shutdown(Shutdown::Both);
                }
                !mine
            });
        drop(listening);
    });
    Ok(tokio_stream::wrappers::ReceiverStream::new(stream))
}

/// Joins the connection the client's first message names to the call
/// (SEC-host-ports-reachable-from-workspace §1).
pub(crate) async fn accept_call(
    mut input: Streaming<AcceptInput>,
    pending: std::sync::Arc<Pending>,
) -> Result<ConnectStream, Status> {
    use brood_proto::v1::accept_input::Input as Accept;
    let id = match input.message().await? {
        Some(AcceptInput {
            input: Some(Accept::Connection(id)),
        }) => id,
        _ => {
            return Err(Status::invalid_argument(
                "an accept starts with `connection`",
            ));
        }
    };
    let (_, socket) = pending
        .sockets
        .lock()
        .unwrap()
        .remove(&id)
        .ok_or_else(|| Status::not_found(format!("no connection {id} waits")))?;
    let (stream, feed) = join(socket)?;
    tokio::spawn(async move {
        loop {
            match input.message().await {
                Ok(Some(AcceptInput {
                    input: Some(Accept::Data(data)),
                })) => {
                    if !feed.send(data) {
                        return;
                    }
                }
                Ok(None) => return,
                _ => {
                    feed.abort();
                    return;
                }
            }
        }
    });
    Ok(stream)
}

/// Sends what the server inside the container sends, until it closes.
fn pump(mut socket: TcpStream, output: mpsc::Sender<Result<ConnectOutput, Status>>) {
    let mut buffer = vec![0u8; 32 * 1024];
    loop {
        match socket.read(&mut buffer) {
            Ok(0) => return,
            Ok(n) => {
                let data = buffer[..n].to_vec();
                if output.blocking_send(Ok(ConnectOutput { data })).is_err() {
                    let _ = socket.shutdown(Shutdown::Both);
                    return;
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => {
                let _ = output.blocking_send(Err(Status::aborted(e.to_string())));
                return;
            }
        }
    }
}

/// The stream of datagrams the servers inside answer, as the generated service returns it.
pub type DatagramsStream = tokio_stream::wrappers::ReceiverStream<Result<Datagram, Status>>;

/// A socket inside the container for one host source, sending to `127.0.0.1` at the port, or to
/// `::1` where the first answer says nothing listens there (§4).
async fn datagram_socket(port: u16, v6: bool) -> std::io::Result<tokio::net::UdpSocket> {
    let (local, target): (SocketAddr, SocketAddr) = if v6 {
        (
            (Ipv6Addr::LOCALHOST, 0).into(),
            (Ipv6Addr::LOCALHOST, port).into(),
        )
    } else {
        (
            (Ipv4Addr::LOCALHOST, 0).into(),
            (Ipv4Addr::LOCALHOST, port).into(),
        )
    };
    let socket = tokio::net::UdpSocket::bind(local).await?;
    socket.connect(target).await?;
    Ok(socket)
}

/// Carries the datagrams of the port of the client's first message: each host source gets a
/// socket of its own inside, whose answers go back named by that source. The sockets close when
/// the call ends.
pub(crate) async fn datagrams_call(
    mut input: Streaming<DatagramInput>,
) -> Result<DatagramsStream, Status> {
    let port = match input.message().await? {
        Some(DatagramInput {
            input: Some(datagram_input::Input::Port(port)),
        }) => u16::try_from(port)
            .ok()
            .filter(|p| *p != 0)
            .ok_or_else(|| Status::invalid_argument(format!("{port} is no port")))?,
        _ => return Err(Status::invalid_argument("datagrams start with `port`")),
    };
    let (output, stream) = mpsc::channel(256);
    tokio::spawn(async move {
        // A task per source, which the set ends with the call.
        // Each source's peer, with the number it was made with, so that an old peer that ends
        // removes no newer one of the same source.
        let mut peers: std::collections::HashMap<String, (u64, mpsc::Sender<Vec<u8>>)> =
            std::collections::HashMap::new();
        let mut made = 0u64;
        let mut serving = tokio::task::JoinSet::new();
        loop {
            let message = tokio::select! {
                message = input.message() => message,
                // A peer that went idle, or whose socket failed, goes; its source's next datagram
                // makes a new one.
                Some(ended) = serving.join_next(), if !serving.is_empty() => {
                    if let Ok((source, number)) = ended
                        && peers.get(&source).is_some_and(|(n, _)| *n == number)
                    {
                        peers.remove(&source);
                    }
                    continue;
                }
            };
            let Ok(Some(DatagramInput {
                input: Some(datagram_input::Input::Datagram(datagram)),
            })) = message
            else {
                return;
            };
            let (_, peer) = peers.entry(datagram.source.clone()).or_insert_with(|| {
                made += 1;
                let (sent, received) = mpsc::channel(64);
                let (source, number, output) = (datagram.source.clone(), made, output.clone());
                serving.spawn(async move { (peer(port, source, received, output).await, number) });
                (made, sent)
            });
            // A peer that fell behind drops the datagram, as a network would.
            if let Err(mpsc::error::TrySendError::Closed(_)) = peer.try_send(datagram.data) {
                peers.remove(&datagram.source);
            }
        }
    });
    Ok(DatagramsStream::new(stream))
}

/// How long a UDP peer without a datagram either way keeps its socket.
const PEER_IDLE: Duration = Duration::from_secs(120);

/// Sends the datagrams of one host `source` to the port inside, and its answers back named by
/// that source. Where nothing listens on the port of `127.0.0.1`, it sends to `::1` from then on.
/// It ends after `PEER_IDLE` without a datagram, and returns its source.
async fn peer(
    port: u16,
    source: String,
    mut datagrams: mpsc::Receiver<Vec<u8>>,
    output: mpsc::Sender<Result<Datagram, Status>>,
) -> String {
    let Ok(mut socket) = datagram_socket(port, false).await else {
        return source;
    };
    let mut on_v6 = false;
    let mut buffer = vec![0u8; 64 * 1024];
    let idle = tokio::time::sleep(PEER_IDLE);
    tokio::pin!(idle);
    loop {
        tokio::select! {
            () = &mut idle => return source,
            data = datagrams.recv() => match data {
                Some(data) => {
                    idle.as_mut().reset(tokio::time::Instant::now() + PEER_IDLE);
                    let _ = socket.send(&data).await;
                }
                None => return source,
            },
            received = socket.recv(&mut buffer) => match received {
                Ok(n) => {
                    idle.as_mut().reset(tokio::time::Instant::now() + PEER_IDLE);
                    let datagram = Datagram {
                        source: source.clone(),
                        data: buffer[..n].to_vec(),
                    };
                    if output.send(Ok(datagram)).await.is_err() {
                        return source;
                    }
                }
                Err(e) if e.kind() == ErrorKind::ConnectionRefused => {
                    if !on_v6 && let Ok(v6) = datagram_socket(port, true).await {
                        socket = v6;
                        on_v6 = true;
                    }
                }
                Err(_) => return source,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// The port of the `n`th call of the test below.
    fn port_of(n: u64) -> u16 {
        (n % 50_000) as u16 + 1
    }

    #[test]
    fn one_moment_of_own_finds_a_port_its_listen_call_binds_or_listens_on() {
        //! Verifies: SEC-host-ports-reachable-from-workspace G-25
        let pending = Arc::new(Pending::default());
        // Calls bind, then listen as `listen_call` does, and the last few listen on: each call
        // from `ended` to below `started` binds or listens at each moment.
        let started = Arc::new(AtomicU64::new(0));
        let ended = Arc::new(AtomicU64::new(0));
        let calls = {
            let pending = Arc::clone(&pending);
            let started = Arc::clone(&started);
            let ended = Arc::clone(&ended);
            std::thread::spawn(move || {
                let mut held = std::collections::VecDeque::new();
                for n in 0..1_000_000u64 {
                    let binding = pending.bind_on(port_of(n));
                    started.store(n + 1, Ordering::SeqCst);
                    held.push_back(pending.listen_on(port_of(n)));
                    drop(binding);
                    if held.len() > 4 {
                        ended.fetch_add(1, Ordering::SeqCst);
                        held.pop_front();
                    }
                }
                held
            })
        };
        while !calls.is_finished() {
            let below = started.load(Ordering::SeqCst);
            let own = pending.own();
            let from = ended.load(Ordering::SeqCst);
            if let Some(n) = (from..below).find(|n| {
                !own.listening.contains(&port_of(*n)) && !own.binding.contains(&port_of(*n))
            }) {
                panic!(
                    "one moment found {} neither listened on nor bound",
                    port_of(n)
                );
            }
        }
        drop(calls.join().unwrap());
    }
}
