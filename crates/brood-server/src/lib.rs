//! The Brood Server: answers the client's calls over one HTTP/2 connection on any byte stream,
//! in production its own standard input and output (API-grpc-over-exec-tunnel §1).

use brood_proto::v1::brood_server::{Brood, BroodServer};
use brood_proto::v1::{HelloReply, HelloRequest, PingReply, PingRequest, TerminalInput};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::service::TowerToHyperService;
use tokio::io::{AsyncRead, AsyncWrite};
use tonic::{Request, Response, Status, Streaming};

mod terminal;

/// The version of this server, the version of the client that placed it
/// (SEC-brood-places-its-server §2).
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The service behind the Brood Server's gRPC connection.
pub struct BroodService {
    protocol_version: u32,
    identity: Identity,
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
        }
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
        terminal::open(request.into_inner())
            .await
            .map(Response::new)
    }
}

/// Serves `service` on one HTTP/2 connection over `io` and returns when the peer closes it.
pub async fn serve<IO>(io: IO, service: BroodService) -> Result<(), hyper::Error>
where
    IO: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let service = TowerToHyperService::new(BroodServer::new(service));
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
                Ok(uid) => user_name(&passwd, uid),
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

/// The name of `uid` in a passwd file, or the number where no entry names it.
fn user_name(passwd: &str, uid: u32) -> String {
    passwd
        .lines()
        .filter_map(|l| {
            let mut fields = l.split(':');
            let name = fields.next()?;
            let id = fields.nth(1)?.parse::<u32>().ok()?;
            (id == uid).then(|| name.to_string())
        })
        .next()
        .unwrap_or_else(|| uid.to_string())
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
    fn user_name_finds_uid_and_falls_back_to_number() {
        let passwd =
            "root:x:0:0:root:/root:/bin/bash\nvscode:x:1000:1000::/home/vscode:/bin/bash\n";
        assert_eq!(user_name(passwd, 1000), "vscode");
        assert_eq!(user_name(passwd, 0), "root");
        assert_eq!(user_name(passwd, 4242), "4242");
    }
}
