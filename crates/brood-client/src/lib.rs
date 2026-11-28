//! The client of the Brood Server: gRPC over one HTTP/2 connection on an Exec Tunnel, opened by
//! the Handshake (API-grpc-over-exec-tunnel §4, §5).

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

pub use brood_proto::PROTOCOL_VERSION;
use brood_proto::v1::brood_client::BroodClient;
use brood_proto::v1::{HelloReply, HelloRequest, PingRequest};
use hyper::body::Incoming;
use hyper::client::conn::http2::SendRequest;
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::io::{AsyncRead, AsyncWrite};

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
