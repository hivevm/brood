//! The core of `brood`: the Backends that reach a container platform, the placement of the Brood
//! Server, and the Exec Tunnel to it.

mod docker;
mod place;

pub use docker::DockerBackend;
pub use place::{BROOD_VERSION, open_tunnel, server_binary, server_dir, target_for};

use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use tokio::io::{AsyncRead, AsyncWrite};

/// One container platform behind the operations Brood needs (ARC-backends-behind-one-trait §1).
pub trait Backend: Send + Sync {
    /// What Brood needs to know of a running container.
    fn inspect(
        &self,
        container: &str,
    ) -> impl Future<Output = Result<ContainerInfo, CoreError>> + Send;

    /// Extracts a tar archive into the container's root directory.
    fn upload(
        &self,
        container: &str,
        archive: Vec<u8>,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Runs a command in the container with its standard streams attached, and returns them as
    /// one byte stream: the Exec Tunnel. Standard error does not enter it.
    fn exec(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
    ) -> impl Future<Output = Result<Tunnel, CoreError>> + Send;
}

/// What Brood knows of a running container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerInfo {
    pub id: String,
    /// The architecture of its image, as the engine names it: `amd64`, `arm64`.
    pub architecture: String,
    /// The `remoteUser` of its `devcontainer.metadata` label, where it has one
    /// (API-devcontainer-cli-starts-workspaces §3).
    pub remote_user: Option<String>,
}

/// The byte stream of an Exec Tunnel: the exec's standard input and output.
pub type Tunnel = Pin<Box<dyn TunnelIo>>;

/// A byte stream in both directions that can cross tasks.
pub trait TunnelIo: AsyncRead + AsyncWrite + Send {}
impl<T: AsyncRead + AsyncWrite + Send> TunnelIo for T {}

/// Why Brood could not reach a container or place its server.
#[derive(Debug)]
pub enum CoreError {
    /// The container engine refused or failed a call.
    Engine(String),
    /// No Brood Server binary lies where Brood looked (OPS-server-binaries-beside-brood §3).
    NoServerBinary(PathBuf),
    /// Brood carries no Brood Server for this architecture (SEC-brood-places-its-server §5).
    UnknownArchitecture(String),
    /// Reading a local file failed.
    Io(std::io::Error),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(e) => write!(f, "the container engine failed: {e}"),
            Self::NoServerBinary(path) => write!(
                f,
                "no Brood Server binary at {}; build it with scripts/build-server.sh, or set \
                 BROOD_SERVER_DIR",
                path.display()
            ),
            Self::UnknownArchitecture(arch) => {
                write!(
                    f,
                    "brood carries no Brood Server for the architecture '{arch}'"
                )
            }
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CoreError {}
