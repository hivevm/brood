//! Forwarded ports on the host: each listens on `127.0.0.1` at the container's port, or the next
//! free one, and carries each connection through the Exec Tunnel by the call `Connect`. The ports
//! a process in the container opens are found by the call `WatchPorts`
//! (API-ports-found-and-forwarded §3, §5, §6).

use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};

use brood_proto::v1::connect_input::Input;
use brood_proto::v1::{ConnectInput, Transport, WatchPortsRequest};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use crate::Connection;

/// A host port that could not be opened, by its number (§6).
#[derive(Debug)]
pub struct PortTaken {
    pub port: u16,
    pub error: std::io::Error,
}

impl fmt::Display for PortTaken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "brood cannot listen on 127.0.0.1:{}: {}",
            self.port, self.error
        )
    }
}

impl std::error::Error for PortTaken {}

/// Listens on the host's `127.0.0.1` at `port`.
pub async fn listen(port: u16) -> Result<TcpListener, PortTaken> {
    TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
        .await
        .map_err(|error| PortTaken { port, error })
}

/// How a holder forwards a port, from `portsAttributes` and `otherPortsAttributes`
/// (API-ports-found-and-forwarded §5, §6, §7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rule {
    pub label: Option<String>,
    pub auto: Auto,
    /// Serve the port on the host at the same port, or not at all.
    pub require_local_port: bool,
    /// The protocol shown with the port, such as `http`.
    pub protocol: Option<String>,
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
    /// A found port no longer listens, and its host port closed.
    Closed { port: u16 },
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

/// Listens on the host's `127.0.0.1` at `port`, or at the next free port above it unless
/// `require_local_port` (§6).
pub async fn listen_near(
    port: u16,
    require_local_port: bool,
) -> Result<(u16, TcpListener), PortTaken> {
    let taken = match listen(port).await {
        Ok(listener) => return Ok((port, listener)),
        Err(taken) if require_local_port => return Err(taken),
        Err(taken) => taken,
    };
    for next in port.saturating_add(1)..=u16::MAX {
        if let Ok(listener) = listen(next).await {
            return Ok((next, listener));
        }
    }
    Err(taken)
}

/// Holds the forwards of a Workspace through `connection`: the ports `named` at once, and each TCP
/// port a process in the Workspace starts to listen on unless its rule ignores it. A found port is
/// served until it no longer listens. `rule` gives each port's rule, and `report` hears of each
/// change. The tunnel is pinged every `every`; every listener closes when a ping fails, a listener
/// fails, or the future is dropped (§5, §6, §9).
pub async fn hold(
    connection: &Connection,
    named: &[u16],
    rule: impl Fn(u16) -> Rule,
    every: std::time::Duration,
    mut report: impl FnMut(Notice),
) -> Ended {
    let (failed, mut failures) = mpsc::unbounded_channel::<String>();
    // A `JoinSet` aborts its tasks when it is dropped, and so closes their listeners.
    let mut serving = tokio::task::JoinSet::new();
    let mut held: std::collections::HashMap<u16, (u16, tokio::task::AbortHandle)> =
        std::collections::HashMap::new();
    let open = async |port: u16, found: bool, serving: &mut tokio::task::JoinSet<_>| {
        let rule = rule(port);
        let mut forward = Forward {
            port,
            host_port: None,
            label: rule.label.clone(),
            protocol: rule.protocol.clone(),
            found,
            error: None,
        };
        let opened = listen_near(port, rule.require_local_port).await;
        let handle = match opened {
            Ok((host_port, listener)) => {
                forward.host_port = Some(host_port);
                let handle = connection.clone_handle();
                let failed = failed.clone();
                let task = serving.spawn(async move {
                    serve(&handle, listener, port, move |e| {
                        let _ = failed.send(e);
                    })
                    .await
                });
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
    for port in named {
        if held.contains_key(port) {
            continue;
        }
        let (notice, handle) = open(*port, false, &mut serving).await;
        if let Some(handle) = handle {
            held.insert(*port, handle);
        }
        report(notice);
    }
    let named: std::collections::HashSet<u16> = named.iter().copied().collect();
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
    loop {
        tokio::select! {
            event = async { events.as_mut()?.message().await.ok().flatten() }, if events.is_some() => {
                let Some(event) = event else {
                    // The stream ended with the tunnel; the next ping tells.
                    events = None;
                    continue;
                };
                let Ok(port) = u16::try_from(event.port) else { continue };
                if event.transport != Transport::Tcp as i32 || named.contains(&port) {
                    continue;
                }
                // A port this holder serves on the same host, as under a network the host and
                // the Workspace share, is not found again.
                if held.values().any(|(host_port, _)| *host_port == port) {
                    continue;
                }
                if event.listening {
                    if held.contains_key(&port) || rule(port).auto == Auto::Ignore {
                        continue;
                    }
                    let (notice, handle) = open(port, true, &mut serving).await;
                    if let Some(handle) = handle {
                        held.insert(port, handle);
                    }
                    report(notice);
                } else if let Some((_, task)) = held.remove(&port) {
                    task.abort();
                    report(Notice::Closed { port });
                }
            }
            Some(failure) = failures.recv() => report(Notice::Failed(failure)),
            Some(done) = serving.join_next(), if !serving.is_empty() => {
                if let Ok(Err(e)) = done {
                    return Ended::Listener(e);
                }
            }
            _ = tick.tick() => {
                sequence += 1;
                if pinging.ping(sequence).await.is_err() {
                    return Ended::Stopped;
                }
            }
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
