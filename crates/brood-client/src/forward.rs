//! Forwarded ports on the host: each listens on `127.0.0.1` at the container's port, or the next
//! free one, and carries each connection through the Exec Tunnel by the call `Connect`. The ports
//! a process in the container opens are found by the call `WatchPorts`
//! (API-daemon-exposes-app-ports §3, §5, §6).

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use brood_proto::v1::connect_input::Input;
use brood_proto::v1::{
    AcceptInput, ConnectInput, Datagram, DatagramInput, ListenRequest, Transport,
    WatchPortsRequest, accept_input, datagram_input,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::mpsc;

use crate::Connection;

/// A host port that could not be opened, by its number (§6).
#[derive(Debug)]
pub struct PortTaken {
    pub port: u16,
    /// The host address it was opened on: `127.0.0.1`, or one an `appPort` names.
    pub address: IpAddr,
    pub error: std::io::Error,
}

impl fmt::Display for PortTaken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "brood cannot listen on {}: {}",
            SocketAddr::new(self.address, self.port),
            self.error
        )
    }
}

impl std::error::Error for PortTaken {}

/// Listens on the host's `127.0.0.1` at `port`.
pub async fn listen(port: u16) -> Result<TcpListener, PortTaken> {
    listen_on(LOOPBACK, port).await
}

/// The host's loopback, where every forward is served but an `appPort` that names an address.
const LOOPBACK: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// Listens on the host's `address` at `port` (API-daemon-exposes-app-ports §13).
async fn listen_on(address: IpAddr, port: u16) -> Result<TcpListener, PortTaken> {
    TcpListener::bind(SocketAddr::new(address, port))
        .await
        .map_err(|error| PortTaken {
            port,
            address,
            error,
        })
}

/// How a holder forwards a port, from `portsAttributes` and `otherPortsAttributes`
/// (API-daemon-exposes-app-ports §5, §6, §7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rule {
    pub label: Option<String>,
    pub auto: Auto,
    /// Serve the port on the host at the same port, or not at all.
    pub require_local_port: bool,
    /// The protocol shown with the port, such as `http`.
    pub protocol: Option<String>,
    /// The host port that serves it, where it is not the same number: a pair of `appPort`
    /// (API-daemon-exposes-app-ports §13).
    pub host_port: Option<u16>,
    /// The host address it is served on, where an `appPort` names one; else `127.0.0.1`
    /// (API-daemon-exposes-app-ports §13).
    pub address: Option<IpAddr>,
}

/// What a holder does with a port it found listening.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Auto {
    /// Forwards it with a notice.
    #[default]
    Notify,
    /// Forwards it without a notice.
    Silent,
    /// Does not forward it.
    Ignore,
}

/// A forward as a holder shows it: the port in the Workspace, the host port that serves it, or the
/// error that keeps it closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forward {
    pub port: u16,
    pub host_port: Option<u16>,
    /// The host address it is served on, where it is not `127.0.0.1`.
    pub address: Option<IpAddr>,
    pub label: Option<String>,
    pub protocol: Option<String>,
    /// Whether a process opened it, rather than the Definition naming it.
    pub found: bool,
    pub error: Option<String>,
}

/// What a holder reports as it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// A port is served, or could not be. `notify` asks the holder's user to be told.
    Opened { forward: Forward, notify: bool },
    /// A found port no longer listens, and its host port closed; `udp` tells a UDP port's.
    Closed { port: u16, udp: bool },
    /// A connection the Workspace refused.
    Failed(String),
}

/// How a holding of forwards ended.
#[derive(Debug)]
pub enum Ended {
    /// The tunnel's ping failed: the Workspace stopped (§9).
    Stopped,
    /// A listener failed.
    Listener(std::io::Error),
}

/// Listens on the host's `address` at `port`, or at the next free port above it unless
/// `require_local_port` (§6, §13).
pub async fn listen_near(
    address: IpAddr,
    port: u16,
    require_local_port: bool,
) -> Result<(u16, TcpListener), PortTaken> {
    let taken = match listen_on(address, port).await {
        Ok(listener) => return Ok((port, listener)),
        Err(taken) if require_local_port => return Err(taken),
        Err(taken) => taken,
    };
    for next in port.saturating_add(1)..=u16::MAX {
        if let Ok(listener) = listen_on(address, next).await {
            return Ok((next, listener));
        }
    }
    Err(taken)
}

/// Binds UDP on the host's `address` at `port`, or at the next free port above it unless
/// `require_local_port` (§6, §13).
pub async fn bind_near(
    address: IpAddr,
    port: u16,
    require_local_port: bool,
) -> Result<(u16, UdpSocket), PortTaken> {
    let bind = |port: u16| UdpSocket::bind(SocketAddr::new(address, port));
    let error = match bind(port).await {
        Ok(socket) => return Ok((port, socket)),
        Err(error) => error,
    };
    if !require_local_port {
        for next in port.saturating_add(1)..=u16::MAX {
            if let Ok(socket) = bind(next).await {
                return Ok((next, socket));
            }
        }
    }
    Err(PortTaken {
        port,
        address,
        error,
    })
}

/// Carries the datagrams `socket` receives to `port` in the Workspace by the call `Datagrams`,
/// each named by its host source, and each answer back to the source it names (§3). It ends when
/// the call ends; the socket closes when it returns or the future is dropped.
pub async fn serve_datagrams(
    connection: &Connection,
    socket: UdpSocket,
    port: u16,
) -> std::io::Result<()> {
    let (sent, received) = mpsc::channel(256);
    let first = DatagramInput {
        input: Some(datagram_input::Input::Port(port.into())),
    };
    if sent.send(first).await.is_err() {
        return Ok(());
    }
    let mut client = connection.client.clone();
    let Ok(answers) = client
        .datagrams(tokio_stream::wrappers::ReceiverStream::new(received))
        .await
    else {
        return Ok(());
    };
    let mut answers = answers.into_inner();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        tokio::select! {
            received = socket.recv_from(&mut buffer) => {
                let (n, source) = received?;
                let datagram = DatagramInput {
                    input: Some(datagram_input::Input::Datagram(Datagram {
                        source: source.to_string(),
                        data: buffer[..n].to_vec(),
                    })),
                };
                // A tunnel that falls behind drops the datagram, as a network would.
                if let Err(mpsc::error::TrySendError::Closed(_)) = sent.try_send(datagram) {
                    return Ok(());
                }
            }
            answer = answers.message() => match answer {
                Ok(Some(answer)) => {
                    if let Ok(source) = answer.source.parse::<SocketAddr>() {
                        let _ = socket.send_to(&answer.data, source).await;
                    }
                }
                _ => return Ok(()),
            },
        }
    }
}

/// Holds the forwards of a Workspace through `connection`: the ports `named` at once, UDP where
/// their rule's protocol is `udp`, and each TCP or UDP port a process in the Workspace starts to
/// listen on unless its rule ignores it. A found port is served until it no longer listens. `rule`
/// gives each port's rule, and `report` hears of each change. The tunnel is pinged every `every`;
/// every listener closes when a ping fails, a listener fails, or the future is dropped (§5, §6,
/// §9).
pub async fn hold(
    connection: &Connection,
    named: &[u16],
    rule: impl Fn(u16) -> Rule,
    every: std::time::Duration,
    mut report: impl FnMut(Notice),
) -> Ended {
    let (failed, mut failures) = mpsc::unbounded_channel::<String>();
    // A listener that failed, which ends the holding.
    let (broke, mut broken) = mpsc::unbounded_channel::<std::io::Error>();
    // The forwards by UDP or TCP and port, each with its host port and its task, which is aborted
    // when it drops, and so closes its listener.
    let mut held: std::collections::HashMap<(bool, u16), (u16, Serving)> =
        std::collections::HashMap::new();
    let open = async |port: u16, udp: bool, found: bool| {
        let rule = rule(port);
        let mut forward = Forward {
            port,
            host_port: None,
            address: rule.address,
            label: rule.label.clone(),
            protocol: if udp {
                Some("udp".to_string())
            } else {
                rule.protocol.clone().filter(|p| p != "udp")
            },
            found,
            error: None,
        };
        let handle = connection.clone_handle();
        let opened = if udp {
            let address = rule.address.unwrap_or(LOOPBACK);
            bind_near(
                address,
                rule.host_port.unwrap_or(port),
                rule.require_local_port,
            )
            .await
            .map(|(host_port, socket)| {
                let broke = broke.clone();
                let task = Serving::spawn(async move {
                    if let Err(e) = serve_datagrams(&handle, socket, port).await {
                        let _ = broke.send(e);
                    }
                });
                (host_port, task)
            })
        } else {
            let address = rule.address.unwrap_or(LOOPBACK);
            listen_near(
                address,
                rule.host_port.unwrap_or(port),
                rule.require_local_port,
            )
            .await
            .map(|(host_port, listener)| {
                let (failed, broke) = (failed.clone(), broke.clone());
                let task = Serving::spawn(async move {
                    let served = serve(&handle, listener, port, move |e| {
                        let _ = failed.send(e);
                    });
                    if let Err(e) = served.await {
                        let _ = broke.send(e);
                    }
                });
                (host_port, task)
            })
        };
        let handle = match opened {
            Ok((host_port, task)) => {
                forward.host_port = Some(host_port);
                Some((host_port, task))
            }
            Err(taken) => {
                forward.error = Some(if rule.require_local_port {
                    format!("{taken}; requireLocalPort keeps it from another port")
                } else {
                    taken.to_string()
                });
                None
            }
        };
        let notify = !found || rule.auto == Auto::Notify;
        (Notice::Opened { forward, notify }, handle)
    };
    let named: Vec<(bool, u16)> = named
        .iter()
        .map(|port| (rule(*port).protocol.as_deref() == Some("udp"), *port))
        .collect();
    for (udp, port) in &named {
        if held.contains_key(&(*udp, *port)) {
            continue;
        }
        let (notice, handle) = open(*port, *udp, false).await;
        if let Some(handle) = handle {
            held.insert((*udp, *port), handle);
        }
        report(notice);
    }
    let mut watching = connection.clone_handle();
    let mut events = match watching.client.watch_ports(WatchPortsRequest {}).await {
        Ok(events) => Some(events.into_inner()),
        Err(e) => {
            report(Notice::Failed(format!(
                "the ports the Workspace opens are not found: {}",
                e.message()
            )));
            None
        }
    };
    let mut pinging = connection.clone_handle();
    let mut sequence = 0;
    let mut tick = tokio::time::interval(every);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    tick.tick().await;
    let ended = loop {
        tokio::select! {
            event = async { events.as_mut()?.message().await.ok().flatten() }, if events.is_some() => {
                let Some(event) = event else {
                    // The stream ended with the tunnel; the next ping tells.
                    events = None;
                    continue;
                };
                let Ok(port) = u16::try_from(event.port) else { continue };
                let udp = event.transport == Transport::Udp as i32;
                let key = (udp, port);
                if named.contains(&key) {
                    continue;
                }
                if event.listening {
                    if held.contains_key(&key) || rule(port).auto == Auto::Ignore {
                        continue;
                    }
                    let (notice, handle) = open(port, udp, true).await;
                    if let Some(handle) = handle {
                        held.insert(key, handle);
                    }
                    report(notice);
                } else if let Some((_, task)) = held.remove(&key) {
                    // The notice follows the listener's close.
                    task.close().await;
                    report(Notice::Closed { port, udp });
                }
            }
            Some(failure) = failures.recv() => report(Notice::Failed(failure)),
            Some(e) = broken.recv() => break Ended::Listener(e),
            _ = tick.tick() => {
                sequence += 1;
                if pinging.ping(sequence).await.is_err() {
                    break Ended::Stopped;
                }
            }
        }
    };
    // Every listener is closed once this returns.
    for (_, (_, task)) in held {
        task.close().await;
    }
    ended
}

/// The task that serves one forward. It is aborted when it drops, which closes its listener.
struct Serving(Option<tokio::task::JoinHandle<()>>);

impl Serving {
    fn spawn(task: impl Future<Output = ()> + Send + 'static) -> Self {
        Self(Some(tokio::spawn(task)))
    }

    /// Aborts the task and waits until it ended, and its listener with it.
    async fn close(mut self) {
        if let Some(task) = self.0.take() {
            task.abort();
            let _ = task.await;
        }
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        if let Some(task) = &self.0 {
            task.abort();
        }
    }
}

/// Carries each connection `listener` accepts to `port` in the Workspace of `connection`, until the
/// listener fails or the future is dropped, which closes the listener and its connections.
/// `failed` hears of each connection the Workspace refused.
pub async fn serve(
    connection: &Connection,
    listener: TcpListener,
    port: u16,
    failed: impl Fn(String) + Clone + Send + 'static,
) -> std::io::Result<()> {
    // The connections end with the forward: a `JoinSet` aborts its tasks when it is dropped.
    let mut connections = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let (socket, _) = accepted?;
                let connection = connection.clone_handle();
                let failed = failed.clone();
                connections.spawn(async move {
                    if let Err(e) = carry(connection, port, socket).await {
                        failed(e);
                    }
                });
            }
            // Ended connections are reaped as they end.
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
        }
    }
}

/// Carries one connection both ways until both sides closed.
async fn carry(connection: Connection, port: u16, socket: TcpStream) -> Result<(), String> {
    let (mut from_host, mut to_host) = socket.into_split();
    let (sent, received) = mpsc::channel(64);
    sent.send(ConnectInput {
        input: Some(Input::Port(port.into())),
    })
    .await
    .map_err(|e| e.to_string())?;
    let mut client = connection.client;
    let mut output = client
        .connect(tokio_stream::wrappers::ReceiverStream::new(received))
        .await
        .map_err(|e| format!("port {port}: {}", e.message()))?
        .into_inner();
    let up = async move {
        let mut buffer = vec![0u8; 32 * 1024];
        while let Ok(n) = from_host.read(&mut buffer).await {
            if n == 0 {
                break;
            }
            let data = ConnectInput {
                input: Some(Input::Data(buffer[..n].to_vec())),
            };
            if sent.send(data).await.is_err() {
                break;
            }
        }
        // Dropping the sender ends the call's stream: the server shuts its socket's sending side.
    };
    let down = async move {
        let result = loop {
            match output.message().await {
                Ok(Some(chunk)) => {
                    if to_host.write_all(&chunk.data).await.is_err() {
                        break Ok(());
                    }
                }
                Ok(None) => break Ok(()),
                Err(e) => break Err(format!("port {port}: {}", e.message())),
            }
        };
        let _ = to_host.shutdown().await;
        result
    };
    let ((), result) = tokio::join!(up, down);
    result
}

/// Holds a port of the host's loopback that the Workspace reaches: `localhost:<port>` in the
/// container, carried through the Exec Tunnel to `127.0.0.1:<port>` of the host
/// (SEC-host-ports-refuse-the-engine §1, §2). It returns when the tunnel ends, or at once
/// with the error that kept it from listening, such as a port taken in the container. A port
/// where the container engine answers is refused at `Listen` and again before each connection,
/// and its connections close (SEC-host-ports-refuse-the-engine §6). `opened` is called once it
/// listens; `failed` with each connection the host refused.
pub async fn reach_host(
    connection: &Connection,
    port: u16,
    opened: impl FnOnce(),
    failed: impl Fn(String) + Clone + Send + 'static,
) -> Result<(), String> {
    let host = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    reach_host_at(connection, port, host, opened, failed).await
}

/// `reach_host`, dialing `host` on the host: a test in one process listens and dials on one
/// machine, where the same port would reach the listener itself.
#[doc(hidden)]
pub async fn reach_host_at(
    connection: &Connection,
    port: u16,
    host: SocketAddr,
    opened: impl FnOnce(),
    failed: impl Fn(String) + Clone + Send + 'static,
) -> Result<(), String> {
    if is_engine(host).await {
        return Err(engine_answers(host));
    }
    let mut client = connection.client.clone();
    let mut events = client
        .listen(ListenRequest { port: port.into() })
        .await
        .map_err(|e| refused_listen(&e))?
        .into_inner();
    opened();
    // The connections end with the forward: a `JoinSet` aborts its tasks when it is dropped, and
    // the end of `Listen` closes them in the container.
    let mut connections = tokio::task::JoinSet::new();
    let (engine_found, mut engine) = mpsc::channel(1);
    loop {
        tokio::select! {
            event = events.message() => match event {
                Ok(Some(event)) => {
                    let connection = connection.clone_handle();
                    let failed = failed.clone();
                    let engine_found = engine_found.clone();
                    connections.spawn(async move {
                        if is_engine(host).await {
                            let _ = engine_found.try_send(());
                            return;
                        }
                        if let Err(e) = carry_to_host(connection, host, event.connection).await {
                            failed(e);
                        }
                    });
                }
                Ok(None) => return Ok(()),
                Err(e) => return Err(e.message().to_string()),
            },
            Some(()) = engine.recv() => return Err(engine_answers(host)),
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
        }
    }
}

/// How long the probe of a host port waits for its answer (SEC-host-ports-refuse-the-engine §6).
const PROBE_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// The error of a host port where the container engine answers.
fn engine_answers(host: SocketAddr) -> String {
    format!(
        "the container engine answers on the host's {host}, which no Workspace may reach; \
         the port is refused"
    )
}

/// Whether the container engine answers on `host`: a plain `GET /_ping` gets the status `200`
/// and a header `Api-Version`, as Docker and Podman answer. A port that is closed, answers
/// otherwise, or answers nothing within `PROBE_WAIT` is not the engine's
/// (SEC-host-ports-refuse-the-engine §6).
async fn is_engine(host: SocketAddr) -> bool {
    let probe = async {
        let mut socket = TcpStream::connect(host).await.ok()?;
        socket
            .write_all(b"GET /_ping HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .ok()?;
        // The sending side stays open: Go's HTTP server, which Docker and Podman use, cancels a
        // request whose client half-closed, and a missed engine would be joined.
        let mut head = Vec::new();
        let mut buffer = [0u8; 1024];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 16 * 1024 {
            let n = socket.read(&mut buffer).await.ok()?;
            if n == 0 {
                break;
            }
            head.extend_from_slice(&buffer[..n]);
            // A server that speaks another protocol is not waited for.
            if !head.starts_with(&b"HTTP/"[..head.len().min(5)]) {
                return Some(false);
            }
        }
        Some(engine_head(&head))
    };
    matches!(
        tokio::time::timeout(PROBE_WAIT, probe).await,
        Ok(Some(true))
    )
}

/// Whether the head of an HTTP answer is the engine's to `GET /_ping`: the status `200` and a
/// header `Api-Version`, whose name is matched without regard to case.
fn engine_head(head: &[u8]) -> bool {
    let text = String::from_utf8_lossy(head);
    let mut lines = text.split("\r\n");
    let mut status = lines.next().unwrap_or_default().split_whitespace();
    let ok =
        status.next().is_some_and(|v| v.starts_with("HTTP/1.")) && status.next() == Some("200");
    ok && lines.take_while(|l| !l.is_empty()).any(|l| {
        l.split_once(':')
            .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case("api-version"))
    })
}

/// Carries the connection `id` the container accepted to `127.0.0.1:<port>` of the host, both
/// ways, until both sides closed. A host that refuses closes it in the container.
async fn carry_to_host(connection: Connection, host: SocketAddr, id: u64) -> Result<(), String> {
    let port = host.port();
    let (sent, received) = mpsc::channel(64);
    sent.send(AcceptInput {
        input: Some(accept_input::Input::Connection(id)),
    })
    .await
    .map_err(|e| e.to_string())?;
    let mut client = connection.client;
    let dialed = TcpStream::connect(host).await;
    let mut output = client
        .accept(tokio_stream::wrappers::ReceiverStream::new(received))
        .await
        .map_err(|e| format!("host port {port}: {}", e.message()))?
        .into_inner();
    let socket = match dialed {
        Ok(socket) => socket,
        Err(e) => {
            // A message out of place makes the server close the connection both ways.
            let _ = sent
                .send(AcceptInput {
                    input: Some(accept_input::Input::Connection(id)),
                })
                .await;
            let _ = output.message().await;
            return Err(format!("host port {port} refused a connection: {e}"));
        }
    };
    let (mut from_host, mut to_host) = socket.into_split();
    let down = async move {
        let mut buffer = vec![0u8; 32 * 1024];
        while let Ok(n) = from_host.read(&mut buffer).await {
            if n == 0 {
                break;
            }
            let data = AcceptInput {
                input: Some(accept_input::Input::Data(buffer[..n].to_vec())),
            };
            if sent.send(data).await.is_err() {
                break;
            }
        }
    };
    let up = async move {
        let result = loop {
            match output.message().await {
                Ok(Some(chunk)) => {
                    if to_host.write_all(&chunk.data).await.is_err() {
                        break Ok(());
                    }
                }
                Ok(None) => break Ok(()),
                Err(e) => break Err(format!("host port {port}: {}", e.message())),
            }
        };
        let _ = to_host.shutdown().await;
        result
    };
    let ((), result) = tokio::join!(down, up);
    result
}

/// The error of a `Listen` the Brood Server refused. A server that predates the call answers it
/// as unimplemented, with no message of its own, so the error names the call and how the new
/// server is taken up (SEC-host-ports-refuse-the-engine §1).
fn refused_listen(status: &tonic::Status) -> String {
    if status.code() == tonic::Code::Unimplemented {
        return "the Workspace's Brood Server predates the call Listen; \
                `brood restart-server` starts the new one"
            .into();
    }
    if status.message().is_empty() {
        return status.code().description().to_string();
    }
    status.message().to_string()
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-host-ports-refuse-the-engine G-25
    use super::{engine_head, refused_listen};

    #[test]
    fn the_engines_answer_is_its_status_and_header_and_another_is_not() {
        // Verifies: SEC-host-ports-refuse-the-engine Q-1
        assert!(engine_head(
            b"HTTP/1.1 200 OK\r\nAPI-Version: 1.41\r\nLibpod-API-Version: 5.2.0\r\n\r\n"
        ));
        assert!(engine_head(
            b"HTTP/1.0 200 OK\r\nApi-Version: 1.47\r\n\r\nOK"
        ));
        assert!(!engine_head(
            b"HTTP/1.1 404 Not Found\r\nApi-Version: 1.47\r\n\r\n"
        ));
        assert!(!engine_head(
            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK"
        ));
        // A header after the head's end is body, not header.
        assert!(!engine_head(b"HTTP/1.1 200 OK\r\n\r\nApi-Version: 1\r\n"));
        assert!(!engine_head(b"SSH-2.0-OpenSSH_9.6\r\n"));
    }

    #[test]
    fn a_server_without_listen_is_named_with_the_restart_and_another_refusal_keeps_its_message() {
        let old = refused_listen(&tonic::Status::unimplemented(""));
        assert!(old.contains("predates the call Listen"), "{old}");
        assert!(old.contains("`brood restart-server`"), "{old}");
        let taken = refused_listen(&tonic::Status::already_exists("port 5432 is listened on"));
        assert_eq!(taken, "port 5432 is listened on");
        let bare = refused_listen(&tonic::Status::unavailable(""));
        assert!(!bare.is_empty());
    }
}
