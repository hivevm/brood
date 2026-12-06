//! Forwarded ports on the host: each listens on `127.0.0.1` at the container's port, and carries
//! each connection through the Exec Tunnel by the call `Connect`
//! (API-ports-forwarded-through-tunnel §3, §5).

use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};

use brood_proto::v1::ConnectInput;
use brood_proto::v1::connect_input::Input;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use crate::Connection;

/// A host port that could not be opened, by its number (§5).
#[derive(Debug)]
pub struct PortTaken {
    pub port: u16,
    pub error: std::io::Error,
}

impl fmt::Display for PortTaken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "brood cannot listen on 127.0.0.1:{}: {}; free the port, and brood forwards it to no \
             other",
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

/// The forwards of a Workspace, opened on the host: a listener per port that opened, and the
/// error of each that did not.
pub struct Opened {
    listeners: Vec<(u16, TcpListener)>,
    results: Vec<(u16, Option<String>)>,
    taken: Vec<PortTaken>,
}

/// How a holding of forwards ended.
#[derive(Debug)]
pub enum Ended {
    /// The tunnel's ping failed: the Workspace stopped (§7).
    Stopped,
    /// A listener failed.
    Listener(std::io::Error),
}

/// Opens each of `ports` on the host's `127.0.0.1`, before any is served (§5).
pub async fn open(ports: &[u16]) -> Opened {
    let mut opened = Opened {
        listeners: Vec::new(),
        results: Vec::new(),
        taken: Vec::new(),
    };
    for port in ports {
        match listen(*port).await {
            Ok(listener) => {
                opened.listeners.push((*port, listener));
                opened.results.push((*port, None));
            }
            Err(taken) => {
                opened.results.push((*port, Some(taken.to_string())));
                opened.taken.push(taken);
            }
        }
    }
    opened
}

impl Opened {
    /// Each port in the order given, with the error that keeps it closed, or `None` where it is
    /// open (§6).
    pub fn results(&self) -> &[(u16, Option<String>)] {
        &self.results
    }

    /// The first port that could not be opened, which `brood forward` ends on (§5).
    pub fn first_taken(&mut self) -> Option<PortTaken> {
        (!self.taken.is_empty()).then(|| self.taken.remove(0))
    }

    /// Serves the open ports through `connection` and pings its tunnel every `every`, until a ping
    /// fails or a listener fails. Every listener and connection closes when it returns, or when
    /// the future is dropped (§7). `failed` hears of each connection the Workspace refused.
    pub async fn hold(
        self,
        connection: &Connection,
        every: std::time::Duration,
        failed: impl Fn(String) + Clone + Send + 'static,
    ) -> Ended {
        // A `JoinSet` aborts its tasks when it is dropped, and so closes their listeners.
        let mut serving = tokio::task::JoinSet::new();
        for (port, listener) in self.listeners {
            let handle = connection.clone_handle();
            let failed = failed.clone();
            serving.spawn(async move { serve(&handle, listener, port, failed).await });
        }
        let mut pinging = connection.clone_handle();
        let mut sequence = 0;
        loop {
            tokio::select! {
                Some(done) = serving.join_next(), if !serving.is_empty() => {
                    if let Ok(Err(e)) = done {
                        return Ended::Listener(e);
                    }
                }
                () = tokio::time::sleep(every) => {
                    sequence += 1;
                    if pinging.ping(sequence).await.is_err() {
                        return Ended::Stopped;
                    }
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
