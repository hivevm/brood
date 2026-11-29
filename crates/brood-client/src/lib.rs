//! The client of the Brood Server: gRPC over one HTTP/2 connection on an Exec Tunnel, opened by
//! the Handshake (API-grpc-over-exec-tunnel §4, §5).

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

pub use brood_proto::PROTOCOL_VERSION;
use brood_proto::v1::brood_client::BroodClient;
use brood_proto::v1::terminal_input::Input;
use brood_proto::v1::terminal_output::Output;
use brood_proto::v1::{
    HelloReply, HelloRequest, PingRequest, TerminalInput, TerminalOpen, TerminalOutput,
    TerminalSize,
};
use hyper::body::Incoming;
use hyper::client::conn::http2::SendRequest;
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;

/// The version of this client, which is the version of the Brood Server it places.
pub const CLIENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A connection to a Brood Server whose Handshake succeeded.
pub struct Session {
    client: BroodClient<Http2>,
    hello: HelloReply,
}

/// Why a session could not be opened or a call failed.
#[derive(Debug)]
pub enum ClientError {
    /// The HTTP/2 connection over the Exec Tunnel failed.
    Transport(hyper::Error),
    /// The Brood Server answered a call with an error.
    Call(tonic::Status),
    /// The Handshake found another protocol version on the server.
    ProtocolMismatch { client: u32, server: u32 },
    /// The stream of a call ended before the client was done with it.
    Closed,
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "the connection to the Brood Server failed: {e}"),
            Self::Call(s) => write!(f, "the Brood Server refused the call: {}", s.message()),
            Self::ProtocolMismatch { client, server } => write!(
                f,
                "protocol version mismatch: this brood speaks protocol {client}, the Brood Server \
                 speaks protocol {server}; use a brood and a Brood Server of the same release"
            ),
            Self::Closed => write!(f, "the Brood Server closed the stream"),
        }
    }
}

impl std::error::Error for ClientError {}

impl Session {
    /// Opens a session over `io` and runs the Handshake. On a protocol mismatch it closes the
    /// tunnel before any other call and returns `ClientError::ProtocolMismatch`.
    pub async fn connect<IO>(io: IO) -> Result<Self, ClientError>
    where
        IO: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let (send, connection) =
            hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(io))
                .await
                .map_err(ClientError::Transport)?;
        tokio::spawn(connection);
        let origin = http::Uri::from_static("http://brood-server");
        let mut client = BroodClient::with_origin(Http2(send), origin);
        let hello = client
            .hello(HelloRequest {
                protocol_version: PROTOCOL_VERSION,
                client_version: CLIENT_VERSION.to_string(),
            })
            .await
            .map_err(ClientError::Call)?
            .into_inner();
        if hello.protocol_version != PROTOCOL_VERSION {
            return Err(ClientError::ProtocolMismatch {
                client: PROTOCOL_VERSION,
                server: hello.protocol_version,
            });
        }
        Ok(Self { client, hello })
    }

    /// What the server reported in the Handshake.
    pub fn hello(&self) -> &HelloReply {
        &self.hello
    }

    /// One round trip; returns the sequence number the server echoed.
    pub async fn ping(&mut self, sequence: u64) -> Result<u64, ClientError> {
        let reply = self
            .client
            .ping(PingRequest { sequence })
            .await
            .map_err(ClientError::Call)?;
        Ok(reply.into_inner().sequence)
    }

    /// Opens an interactive terminal: the user's login shell in the container, on a
    /// pseudo-terminal of `size` whose `$TERM` is `term`, or the server's default where it is
    /// empty.
    pub async fn terminal(&mut self, term: &str, size: Size) -> Result<Terminal, ClientError> {
        let (input, typed) = mpsc::channel(64);
        let open = Input::Open(TerminalOpen {
            term: term.to_string(),
            size: Some(size.into()),
        });
        let keys = Keys(input);
        keys.send(open).await?;
        let output = self
            .client
            .terminal(tokio_stream::wrappers::ReceiverStream::new(typed))
            .await
            .map_err(ClientError::Call)?
            .into_inner();
        Ok(Terminal { keys, output })
    }
}

/// The size of a terminal in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub rows: u16,
    pub cols: u16,
}

impl From<Size> for TerminalSize {
    fn from(size: Size) -> Self {
        Self {
            rows: size.rows.into(),
            cols: size.cols.into(),
        }
    }
}

/// An open terminal: its input, which may be cloned and sent from several tasks, and its output.
pub struct Terminal {
    keys: Keys,
    output: tonic::Streaming<TerminalOutput>,
}

/// The sending side of a terminal.
#[derive(Clone)]
pub struct Keys(mpsc::Sender<TerminalInput>);

/// What a terminal shows next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Bytes the terminal wrote.
    Output(Vec<u8>),
    /// The shell ended; the last event of a terminal.
    Exit(ExitStatus),
}

/// How a shell ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitStatus {
    /// The exit code; 0 where a signal ended the shell.
    pub code: i32,
    /// The signal that ended the shell, or 0.
    pub signal: i32,
}

impl ExitStatus {
    /// The status a shell reports for it: the code, or 128 plus the signal.
    pub fn as_shell_status(&self) -> i32 {
        if self.signal != 0 {
            128 + self.signal
        } else {
            self.code
        }
    }
}

impl Keys {
    async fn send(&self, input: Input) -> Result<(), ClientError> {
        self.0
            .send(TerminalInput { input: Some(input) })
            .await
            .map_err(|_| ClientError::Closed)
    }

    /// Types `data` into the terminal.
    pub async fn write(&self, data: &[u8]) -> Result<(), ClientError> {
        self.send(Input::Data(data.to_vec())).await
    }

    /// Tells the terminal its new size.
    pub async fn resize(&self, size: Size) -> Result<(), ClientError> {
        self.send(Input::Resize(size.into())).await
    }
}

impl Terminal {
    /// The input of the terminal.
    pub fn keys(&self) -> Keys {
        self.keys.clone()
    }

    /// The next event, or `None` once the stream ended without one.
    pub async fn next(&mut self) -> Result<Option<Event>, ClientError> {
        loop {
            let Some(message) = self.output.message().await.map_err(ClientError::Call)? else {
                return Ok(None);
            };
            match message.output {
                Some(Output::Data(data)) => return Ok(Some(Event::Output(data))),
                Some(Output::Exit(exit)) => {
                    return Ok(Some(Event::Exit(ExitStatus {
                        code: exit.code,
                        signal: exit.signal,
                    })));
                }
                None => continue,
            }
        }
    }
}

/// The sending half of hyper's HTTP/2 connection as the tower service the generated client calls.
#[derive(Clone)]
struct Http2(SendRequest<tonic::body::Body>);

impl tower::Service<http::Request<tonic::body::Body>> for Http2 {
    type Response = http::Response<Incoming>;
    type Error = hyper::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.0.poll_ready(cx)
    }

    fn call(&mut self, request: http::Request<tonic::body::Body>) -> Self::Future {
        Box::pin(self.0.send_request(request))
    }
}
