//! Forwarded ports: a connection of the host, carried by the call `Connect`, to a server inside
//! the container (API-ports-forwarded-through-tunnel §3, §4).
//!
//! As the processes service does, the socket is served by plain threads, so the server needs no
//! I/O driver of tokio, and it listens on no port (API-grpc-over-exec-tunnel §2).

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpStream};
use std::sync::mpsc as sync;
use std::time::Duration;

use brood_proto::v1::connect_input::Input;
use brood_proto::v1::{ConnectInput, ConnectOutput};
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
    let reading = socket
        .try_clone()
        .map_err(|e| Status::internal(e.to_string()))?;
    let (output, stream) = mpsc::channel(64);
    std::thread::spawn(move || pump(reading, output));

    // What the host's connection sends goes to the socket by a thread of its own; the end of the
    // client's stream shuts the socket's sending side.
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
    tokio::spawn(async move {
        loop {
            match input.message().await {
                Ok(Some(ConnectInput {
                    input: Some(Input::Data(data)),
                })) => {
                    if sent.send(data).is_err() {
                        return;
                    }
                }
                // The client stopped sending: the socket's sending side shuts, the reading goes
                // on until the server inside closes.
                Ok(None) => return,
                // A cancelled call, or a message out of place: the connection ends both ways,
                // so that no thread waits on a socket nobody reads.
                _ => {
                    let _ = aborting.shutdown(Shutdown::Both);
                    return;
                }
            }
        }
    });
    Ok(tokio_stream::wrappers::ReceiverStream::new(stream))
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
