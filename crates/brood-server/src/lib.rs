//! The Brood Server: answers the client's calls over HTTP/2 connections on any byte stream, in
//! production each connection a relay makes on its Unix socket
//! (API-server-relay-and-listen-ports §1, §5).

use brood_proto::v1::brood_server::{Brood, BroodServer};
use brood_proto::v1::{
    AcceptInput, ConnectInput, DatagramInput, HelloReply, HelloRequest, KillSessionReply,
    KillSessionRequest, ListDirReply, ListDirRequest, ListSessionsReply, ListSessionsRequest,
    ListenRequest, PingReply, PingRequest, ProcessInput, ReadFileRequest, TerminalInput,
    WatchPortsRequest, WriteFileInput, WriteFileReply,
};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::service::TowerToHyperService;
use tokio::io::{AsyncRead, AsyncWrite};
use tonic::{Request, Response, Status, Streaming};

pub mod daemon;
mod files;
mod forward;
mod ports;
mod process;
pub mod sessions;
mod terminal;

/// The version of this server, the version of the client that placed it
/// (SEC-servers-placed-and-pruned §2).
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The variable that names, comma-separated, the variables the server removes from its
/// environment before it starts anything: a `remoteEnv` entry of `null`. An engine's exec cannot
/// unset a variable on every engine, so `brood-core` passes the names here.
pub const UNSET_VARIABLE: &str = "BROOD_UNSET";

/// The variable that holds the id of the Session a process runs in, so that a program found by its
/// pid names its Session (API-conversations-listed-by-transcript §2).
pub const SESSION_VARIABLE: &str = "BROOD_SESSION";

/// The names in a value of `UNSET_VARIABLE`.
pub fn names_to_unset(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').filter(|name| !name.is_empty())
}

/// The service behind the Brood Server's gRPC connections, with the Sessions they share.
pub struct BroodService {
    protocol_version: u32,
    identity: Identity,
    sessions: std::sync::Arc<sessions::Sessions>,
    /// The connections `Listen` accepted, until `Accept` takes them.
    pending: std::sync::Arc<forward::Pending>,
}

/// What the Handshake reports about the server's side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub os: String,
    pub user: String,
}

impl BroodService {
    /// A service that speaks `protocol_version` and reports `identity`. Production passes
    /// `brood_proto::PROTOCOL_VERSION` and `Identity::of_this_process()`.
    pub fn new(protocol_version: u32, identity: Identity) -> Self {
        Self {
            protocol_version,
            identity,
            sessions: Default::default(),
            pending: Default::default(),
        }
    }
}

impl BroodService {
    /// The Sessions every connection of this service shares.
    pub fn sessions(&self) -> std::sync::Arc<sessions::Sessions> {
        std::sync::Arc::clone(&self.sessions)
    }
}

#[tonic::async_trait]
impl Brood for BroodService {
    async fn hello(&self, _request: Request<HelloRequest>) -> Result<Response<HelloReply>, Status> {
        Ok(Response::new(HelloReply {
            protocol_version: self.protocol_version,
            server_version: SERVER_VERSION.to_string(),
            os: self.identity.os.clone(),
            user: self.identity.user.clone(),
            pid: std::process::id(),
            sessions: self.sessions.len() as u32,
        }))
    }

    async fn ping(&self, request: Request<PingRequest>) -> Result<Response<PingReply>, Status> {
        Ok(Response::new(PingReply {
            sequence: request.into_inner().sequence,
        }))
    }

    type TerminalStream = terminal::TerminalStream;

    async fn terminal(
        &self,
        request: Request<Streaming<TerminalInput>>,
    ) -> Result<Response<Self::TerminalStream>, Status> {
        terminal::open(request.into_inner(), std::sync::Arc::clone(&self.sessions))
            .await
            .map(Response::new)
    }

    async fn kill_session(
        &self,
        request: Request<KillSessionRequest>,
    ) -> Result<Response<KillSessionReply>, Status> {
        let request = request.into_inner();
        let number = if request.signal == 0 {
            rustix::process::Signal::TERM.as_raw()
        } else {
            request.signal
        };
        let signal = rustix::process::Signal::from_named_raw(number)
            .ok_or_else(|| Status::invalid_argument(format!("no signal {number}")))?;
        let session = self.sessions.get(request.session).ok_or_else(|| {
            Status::not_found(format!("no Session {} in this server", request.session))
        })?;
        if !session.kill(signal) {
            return Err(Status::failed_precondition(format!(
                "Session {} has ended",
                request.session
            )));
        }
        Ok(Response::new(KillSessionReply {}))
    }

    async fn list_sessions(
        &self,
        _request: Request<ListSessionsRequest>,
    ) -> Result<Response<ListSessionsReply>, Status> {
        Ok(Response::new(ListSessionsReply {
            sessions: self.sessions.list(),
        }))
    }

    type ReadFileStream = files::ReadFileStream;

    async fn read_file(
        &self,
        request: Request<ReadFileRequest>,
    ) -> Result<Response<Self::ReadFileStream>, Status> {
        files::read(request.into_inner().path)
            .await
            .map(Response::new)
    }

    type ShowFileStream = files::ReadFileStream;

    async fn show_file(
        &self,
        request: Request<ReadFileRequest>,
    ) -> Result<Response<Self::ShowFileStream>, Status> {
        files::show(request.into_inner().path)
            .await
            .map(Response::new)
    }

    async fn write_file(
        &self,
        request: Request<Streaming<WriteFileInput>>,
    ) -> Result<Response<WriteFileReply>, Status> {
        let written = files::write(request.into_inner()).await?;
        Ok(Response::new(WriteFileReply { written }))
    }

    async fn list_dir(
        &self,
        request: Request<ListDirRequest>,
    ) -> Result<Response<ListDirReply>, Status> {
        let entries = files::list(request.into_inner().path).await?;
        Ok(Response::new(ListDirReply { entries }))
    }

    type RunStream = process::RunStream;

    async fn run(
        &self,
        request: Request<Streaming<ProcessInput>>,
    ) -> Result<Response<Self::RunStream>, Status> {
        process::run(request.into_inner(), std::sync::Arc::clone(&self.sessions))
            .await
            .map(Response::new)
    }

    type ConnectStream = forward::ConnectStream;

    async fn connect(
        &self,
        request: Request<Streaming<ConnectInput>>,
    ) -> Result<Response<Self::ConnectStream>, Status> {
        forward::connect_call(request.into_inner())
            .await
            .map(Response::new)
    }

    type DatagramsStream = forward::DatagramsStream;

    async fn datagrams(
        &self,
        request: Request<Streaming<DatagramInput>>,
    ) -> Result<Response<Self::DatagramsStream>, Status> {
        forward::datagrams_call(request.into_inner())
            .await
            .map(Response::new)
    }

    type ListenStream = forward::ListenStream;

    async fn listen(
        &self,
        request: Request<ListenRequest>,
    ) -> Result<Response<Self::ListenStream>, Status> {
        forward::listen_call(
            request.into_inner().port,
            std::sync::Arc::clone(&self.pending),
        )
        .await
        .map(Response::new)
    }

    type AcceptStream = forward::ConnectStream;

    async fn accept(
        &self,
        request: Request<Streaming<AcceptInput>>,
    ) -> Result<Response<Self::AcceptStream>, Status> {
        forward::accept_call(request.into_inner(), std::sync::Arc::clone(&self.pending))
            .await
            .map(Response::new)
    }

    type WatchPortsStream = ports::WatchPortsStream;

    async fn watch_ports(
        &self,
        _request: Request<WatchPortsRequest>,
    ) -> Result<Response<Self::WatchPortsStream>, Status> {
        Ok(Response::new(ports::watch(
            ports::PROC_NET,
            ports::EVERY,
            Some(std::sync::Arc::clone(&self.pending)),
        )))
    }
}

/// Serves `service` on one HTTP/2 connection over `io` and returns when the peer closes it.
pub async fn serve<IO>(io: IO, service: BroodService) -> Result<(), hyper::Error>
where
    IO: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    serve_shared(io, std::sync::Arc::new(service)).await
}

/// Serves one connection over `io` with a service that other connections share.
pub async fn serve_shared<IO>(
    io: IO,
    service: std::sync::Arc<BroodService>,
) -> Result<(), hyper::Error>
where
    IO: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let service = TowerToHyperService::new(BroodServer::from_arc(service));
    hyper::server::conn::http2::Builder::new(TokioExecutor::new())
        .serve_connection(TokioIo::new(io), service)
        .await
}

impl Identity {
    /// The operating system and user of this process, read from `/etc/os-release` and
    /// `/etc/passwd`. A static binary has no C library to ask.
    pub fn of_this_process() -> Self {
        let uid = std::fs::metadata("/proc/self").map(|m| std::os::unix::fs::MetadataExt::uid(&m));
        let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
        Self {
            os: os_name(&os_release, std::env::consts::ARCH),
            user: match uid {
                Ok(uid) => terminal::Account::of(&passwd, uid).name,
                Err(_) => "unknown".to_string(),
            },
        }
    }
}

/// The `PRETTY_NAME` of an os-release file and the architecture, or "Linux" where the file has
/// none, as in an image built from `scratch`.
fn os_name(os_release: &str, arch: &str) -> String {
    let name = os_release
        .lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| v.trim_matches('"').to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "Linux".to_string());
    format!("{name} ({arch})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_name_reads_pretty_name() {
        let release = "NAME=\"Debian GNU/Linux\"\nPRETTY_NAME=\"Debian GNU/Linux 12 (bookworm)\"\n";
        assert_eq!(
            os_name(release, "x86_64"),
            "Debian GNU/Linux 12 (bookworm) (x86_64)"
        );
    }

    #[test]
    fn os_name_without_release_file_is_linux() {
        assert_eq!(os_name("", "aarch64"), "Linux (aarch64)");
    }

    #[test]
    fn the_names_to_unset_are_comma_separated() {
        let names: Vec<&str> = super::names_to_unset("A,,B_2,").collect();
        assert_eq!(names, ["A", "B_2"]);
    }
}
