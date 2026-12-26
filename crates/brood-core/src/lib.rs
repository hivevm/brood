//! The core of `brood`: the Backends that reach a container platform, the start of a Workspace
//! from its Definition, the placement of the Brood Server, and the Exec Tunnel to it.

mod aside;
pub mod bounded;
mod build;
pub mod claude;
pub mod claude_data;
pub mod clones;
pub mod display;
mod docker;
pub mod ending;
#[cfg(test)]
mod fake;
pub mod features;
pub mod gh;
pub mod git;
pub mod git_config;
mod home;
pub mod host_access;
pub mod host_copy;
pub mod ids;
pub mod labels;
pub mod logins;
pub mod opener;
pub mod own_volume;
mod place;
pub mod rebuild;
pub mod removal;
pub mod settings;
mod socket;
pub mod start_steps;
pub mod trust;
pub mod workspace;
pub mod xdg;

pub use brood_devcontainer::{
    AppPort, Command, Mount, MountKind, OnAutoForward, PortAttributes, PortProtocol,
    PortsAttributes, vscode,
};
pub use docker::DockerBackend;
pub use place::{BROOD_VERSION, Servers, open_tunnel, restart_server, servers, target_for};

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use tokio::io::{AsyncRead, AsyncWrite};

/// One container platform behind the operations Brood needs
/// (ARC-backends-open-to-new-operations §1).
pub trait Backend: Send + Sync {
    /// The containers, running or not, that carry the label `label`.
    fn list(
        &self,
        label: &str,
    ) -> impl Future<Output = Result<Vec<ContainerSummary>, CoreError>> + Send;

    /// Every container of the engine, running or not, as `docker ps -a` shows it
    /// (API-foreign-containers-started-stopped-removed §2).
    fn containers(&self) -> impl Future<Output = Result<Vec<ContainerEntry>, CoreError>> + Send;

    /// Every volume of the engine (API-volumes-networks-watched-read-only §1).
    fn volumes(&self) -> impl Future<Output = Result<Vec<VolumeEntry>, CoreError>> + Send;

    /// Every network of the engine (API-volumes-networks-watched-read-only §1).
    fn networks(&self) -> impl Future<Output = Result<Vec<NetworkEntry>, CoreError>> + Send;

    /// The size in bytes of each volume, by name, where the engine tells it
    /// (API-volumes-networks-watched-read-only §1).
    fn volume_sizes(&self) -> impl Future<Output = Result<HashMap<String, i64>, CoreError>> + Send;

    /// Pulls `image` unless the engine already holds it.
    fn pull(&self, image: &str) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Pulls `image` again, also where the engine holds it
    /// (API-workspace-rebuilt-from-its-definition §8).
    fn pull_anew(&self, image: &str) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Names the image `image` `repo:tag` too, which then names no other.
    fn tag(
        &self,
        image: &str,
        repo: &str,
        tag: &str,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Takes the name `name` from its image, never by force: the engine refuses the last name of
    /// an image a container uses.
    fn untag(&self, name: &str) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// The id and configuration of `image`; `None` where the engine does not hold it.
    fn image(
        &self,
        image: &str,
    ) -> impl Future<Output = Result<Option<ImageInfo>, CoreError>> + Send;

    /// Commits the container to the image `repo:tag`, with `config` as the image's
    /// configuration.
    fn commit(
        &self,
        container: &str,
        repo: &str,
        tag: &str,
        config: ImageInfo,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Builds the image `request.tag` from `archive`, a tar of the build's context, with the
    /// classic builder. Each line the builder writes goes to `output`; a build that fails returns
    /// the builder's message (ARC-images-built-from-dockerfile §5).
    fn build(
        &self,
        archive: Vec<u8>,
        request: &BuildRequest,
        output: &(dyn Fn(String) + Send + Sync),
    ) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Creates a container and returns its id.
    fn create(&self, spec: ContainerSpec)
    -> impl Future<Output = Result<String, CoreError>> + Send;

    /// Starts a created or stopped container.
    fn start(&self, container: &str) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Holds every process of a running container still, until `unpause`.
    fn pause(&self, container: &str) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Lets the processes of a paused container go on.
    fn unpause(&self, container: &str) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// What Brood needs to know of a running container.
    fn inspect(
        &self,
        container: &str,
    ) -> impl Future<Output = Result<ContainerInfo, CoreError>> + Send;

    /// Extracts a tar archive into the folder `path` of the container, its root `/` or a folder
    /// of one of its volumes, which the engine resolves into the volume also where the container
    /// does not run (SEC-git-config-in-a-volume §8).
    fn upload(
        &self,
        container: &str,
        path: &str,
        archive: Vec<u8>,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Whether the engine runs rootless, where a container's root is the host's user.
    fn rootless(&self) -> impl Future<Output = Result<bool, CoreError>> + Send;

    /// The CPUs and memory the engine offers its containers
    /// (API-host-requirements-checked-not-enforced §3).
    fn capacity(&self) -> impl Future<Output = Result<Capacity, CoreError>> + Send;

    /// The folders on this host that hold the engine's images, containers, and volumes, as the
    /// engine names them; none where the engine may run on another machine. One may be missing here
    /// all the same (API-engine-capacity-shown §4).
    fn data_folders(
        &self,
    ) -> impl Future<Output = Result<Vec<std::path::PathBuf>, CoreError>> + Send;

    /// What the running container uses now, as the engine counts it (API-workspace-usage §1).
    fn usage(&self, container: &str) -> impl Future<Output = Result<Usage, CoreError>> + Send;

    /// What the container holds on the disk, running or not; `None` where the engine has no such
    /// container. The engine reads every file the container wrote, which may take a minute:
    /// only a client's request may call it (API-container-storage-measured-on-demand §1, §4).
    fn storage(
        &self,
        container: &str,
    ) -> impl Future<Output = Result<Option<Storage>, CoreError>> + Send;

    /// Whether the engine maps the host user to the same UID in a container by the user namespace
    /// `keep-id`: Podman, rootless (ARC-host-ids-gated-per-engine).
    fn keep_id(&self) -> impl Future<Output = Result<bool, CoreError>> + Send;

    /// Whether the engine confines its containers by SELinux: it reports `name=selinux` among
    /// its security options (SEC-selinux-off-and-no-relabel §1).
    fn selinux(&self) -> impl Future<Output = Result<bool, CoreError>> + Send;

    /// Creates the volume `name` with `labels` unless the engine has it
    /// (OPS-claude-data-kept-per-workspace §3, §8).
    fn create_volume(
        &self,
        name: &str,
        labels: &HashMap<String, String>,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Removes the volume `name`; one the engine does not have is no error
    /// (OPS-claude-data-kept-per-workspace §10, §11).
    fn remove_volume(&self, name: &str) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Waits until the container ends, and returns its exit code.
    fn wait(&self, container: &str) -> impl Future<Output = Result<i64, CoreError>> + Send;

    /// What the container wrote to its standard output and error.
    fn logs(&self, container: &str) -> impl Future<Output = Result<String, CoreError>> + Send;

    /// What the container writes to its standard output and error from `since`, in seconds since
    /// the Unix epoch, as it writes it, until it stops (OPS-one-collector-shown-per-signal §6).
    /// Each part the engine gives, a line or a piece of a long one, begins with the engine's time
    /// of it, in RFC 3339, and a space, which `stamped` reads.
    fn follow_logs(
        &self,
        container: &str,
        since: i64,
    ) -> impl Future<Output = Result<LogStream, CoreError>> + Send;

    /// The container's last `lines` lines of standard output and error, then each it writes, until
    /// it stops (API-foreign-containers-started-stopped-removed §2).
    fn tail_logs(
        &self,
        container: &str,
        lines: usize,
    ) -> impl Future<Output = Result<LogStream, CoreError>> + Send;

    /// Removes the container, running or not.
    fn remove(&self, container: &str) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Stops a container with the signal and the time to wait the engine has for it, and answers
    /// once it stopped (API-foreign-containers-started-stopped-removed §2).
    fn stop(&self, container: &str) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Removes a stopped container and keeps its volumes, anonymous ones included. The engine
    /// refuses one that runs (API-foreign-containers-started-stopped-removed §2).
    fn remove_stopped(&self, container: &str)
    -> impl Future<Output = Result<(), CoreError>> + Send;

    /// Whether the engine removes a container once it stops, as one started with `--rm`
    /// (API-foreign-containers-started-stopped-removed §2).
    fn removed_once_stopped(
        &self,
        container: &str,
    ) -> impl Future<Output = Result<bool, CoreError>> + Send;

    /// The size of the file at `path` in the container, from the engine's stat of it; `None`
    /// where nothing lies there.
    fn file_size(
        &self,
        container: &str,
        path: &str,
    ) -> impl Future<Output = Result<Option<u64>, CoreError>> + Send;

    /// Where the symbolic link at `path` in the container points, by the engine's stat of it;
    /// `None` where `path` is no link, or nothing lies there.
    fn link_target(
        &self,
        container: &str,
        path: &str,
    ) -> impl Future<Output = Result<Option<String>, CoreError>> + Send;

    /// The tar archive of the file or folder at `path` in the container, its volumes included;
    /// `None` where nothing lies there. The container need not run.
    fn download(
        &self,
        container: &str,
        path: &str,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, CoreError>> + Send;

    /// The tar archive of the file or folder at `path` in the container as the engine sends it,
    /// to read entry by entry; `None` where nothing lies there. The container need not run.
    fn download_stream(
        &self,
        container: &str,
        path: &str,
    ) -> impl Future<Output = Result<Option<Archive>, CoreError>> + Send;

    /// Runs a command in a running container as `user`, waits for it, and returns its exit code
    /// and what it wrote.
    fn run(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
    ) -> impl Future<Output = Result<(i64, String), CoreError>> + Send;

    /// Runs a command in the container with its standard streams attached, and returns them as
    /// one byte stream: the Exec Tunnel. Standard error does not enter it. `env` holds
    /// `NAME=value` pairs.
    fn exec(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
        env: Vec<String>,
    ) -> impl Future<Output = Result<Tunnel, CoreError>> + Send;

    /// Starts a command in a running container as `user` with `env`, detached: the engine owns
    /// the process, which outlives every client's exec (API-server-relay-and-listen-ports §1).
    fn exec_detached(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
        env: Vec<String>,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;
}

/// The CPUs and memory an engine offers its containers: the host's, or its virtual machine's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capacity {
    pub cpus: u64,
    /// In bytes.
    pub memory: u64,
}

/// What a running container uses, as the engine counts it at one moment. A value the engine does
/// not report is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    /// The share of CPU time, 100 for each CPU kept busy, over the engine's last interval.
    pub cpu_percent: Option<f64>,
    /// The memory in use, in bytes, without the page cache the kernel may drop.
    pub memory: Option<u64>,
    /// The memory the container may use, in bytes: its limit, or the engine's whole memory.
    pub memory_limit: Option<u64>,
    /// The processes and threads that run.
    pub pids: Option<u64>,
    /// The bytes received and sent on every network of the container.
    pub net_rx: Option<u64>,
    pub net_tx: Option<u64>,
    /// The bytes read from and written to block devices.
    pub block_read: Option<u64>,
    pub block_write: Option<u64>,
}

/// What a container holds on the disk, in bytes, without its volumes, its bind mounts, and the logs
/// the engine keeps. A number the engine does not report is `None`
/// (API-container-storage-measured-on-demand §1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Storage {
    /// What its writable layer holds.
    pub writable: Option<u64>,
    /// That together with its image, whose layers other containers may share.
    pub total: Option<u64>,
}

/// What Brood knows of a running container.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContainerInfo {
    pub id: String,
    /// The architecture of its image, as the engine names it: `amd64`, `arm64`.
    pub architecture: String,
    /// The `remoteUser` of its `devcontainer.metadata` label, where it has one
    /// (API-definition-subset-grown-by-adrs §7).
    pub remote_user: Option<String>,
    /// The `remoteEnv` of that label: the environment of the processes Brood starts, `None` to
    /// unset a variable.
    pub remote_env: Vec<(String, Option<String>)>,
    /// Its own environment, as the engine's inspect names it: the image's, `containerEnv`, and
    /// the Features', which `${containerEnv:...}` in `remote_env` reads; `None` where the engine
    /// named none (API-container-env-in-remote-env §3).
    pub container_env: Option<Vec<(String, String)>>,
    /// The directory its execs start in: the Workspace's folder.
    pub working_dir: String,
    /// The `forwardPorts` of its `devcontainer.metadata` label
    /// (API-daemon-exposes-app-ports §2).
    pub forward_ports: Vec<u16>,
    /// Its `portsAttributes` and `otherPortsAttributes` (API-daemon-exposes-app-ports §2).
    pub ports_attributes: brood_devcontainer::PortsAttributes,
    /// Whether it shares the host's network, where its ports are the host's already and none is
    /// forwarded as found.
    pub host_network: bool,
    /// Its labels, as the engine names them: Brood's own records of what the holder of its
    /// forwards reads, such as `appPort` (API-daemon-exposes-app-ports §13).
    pub labels: std::collections::HashMap<String, String>,
    /// The host paths it binds, each with its target, as the engine names them: what it was
    /// created with, which a start of it keeps (SEC-home-reached-by-named-folders §5).
    pub binds: Vec<(String, String)>,
}

/// An image's id and the configuration a container of it starts with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImageInfo {
    pub id: String,
    /// As the engine names it: `amd64`, `arm64`. A commit leaves it to the engine.
    pub architecture: String,
    /// The user its containers run as; empty for root.
    pub user: String,
    /// `NAME=value` pairs.
    pub env: Vec<String>,
    pub entrypoint: Vec<String>,
    pub cmd: Vec<String>,
    pub working_dir: String,
    pub labels: HashMap<String, String>,
}

/// A container as a listing shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerSummary {
    pub id: String,
    pub labels: HashMap<String, String>,
    /// The state the engine reports: `running`, `exited`, and so on.
    pub state: String,
}

/// A container of the engine, whoever started it, as `docker ps -a` shows it
/// (API-foreign-containers-started-stopped-removed §2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContainerEntry {
    pub id: String,
    /// Its name, without the leading slash the engine writes.
    pub name: String,
    pub image: String,
    /// The state the engine reports: `running`, `exited`, and so on.
    pub state: String,
    /// The engine's line for people, such as `Up 2 hours` or `Exited (0) 3 days ago`.
    pub status: String,
    pub ports: Vec<PublishedPort>,
    /// When it was created, in seconds since the Unix epoch.
    pub created: i64,
    pub labels: HashMap<String, String>,
    /// The names of the volumes it mounts (API-volumes-networks-watched-read-only §1).
    pub volumes: Vec<String>,
    /// The names of the networks it joins (API-volumes-networks-watched-read-only §1).
    pub networks: Vec<String>,
}

/// A volume of the engine, as `docker volume ls` shows it
/// (API-volumes-networks-watched-read-only §1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VolumeEntry {
    pub name: String,
    /// The engine's plugin for it, such as `local`.
    pub driver: String,
    /// `local` or `global`.
    pub scope: String,
    pub mountpoint: String,
    /// When it was created, as the engine writes it; empty where it does not.
    pub created: String,
    pub labels: HashMap<String, String>,
}

/// A network of the engine, as `docker network ls` shows it
/// (API-volumes-networks-watched-read-only §1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkEntry {
    pub id: String,
    pub name: String,
    /// Its kind, such as `bridge` or `host`.
    pub driver: String,
    pub scope: String,
    pub subnets: Vec<Subnet>,
    /// Whether it is cut off from outside the engine.
    pub internal: bool,
    /// When it was created, as the engine writes it; empty where it does not.
    pub created: String,
    pub labels: HashMap<String, String>,
}

/// A subnet of a network, and its gateway where it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Subnet {
    pub subnet: String,
    pub gateway: Option<String>,
}

/// A port of a container, and where the host publishes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublishedPort {
    pub container_port: u16,
    /// `tcp`, `udp`, or `sctp`.
    pub protocol: String,
    /// The host's address and port; `None` where the port is exposed and not published.
    pub host_ip: Option<String>,
    pub host_port: Option<u16>,
}

/// What an image is built with, beside its context.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildRequest {
    /// The Dockerfile's path in the context's archive.
    pub dockerfile: String,
    pub tag: String,
    pub args: std::collections::BTreeMap<String, String>,
    /// The stage the image is; the last where `None`.
    pub target: Option<String>,
    /// Build without the engine's cache, from a base image pulled again
    /// (API-workspace-rebuilt-from-its-definition §8).
    pub anew: bool,
}

/// What a container is created from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerSpec {
    pub image: String,
    pub labels: HashMap<String, String>,
    /// `NAME=value` pairs.
    pub env: Vec<String>,
    /// The user the container runs as; the image's where `None`.
    pub user: Option<String>,
    /// The directory the container and its execs start in.
    pub working_dir: String,
    pub entrypoint: Vec<String>,
    pub mounts: Vec<Mount>,
    /// The user namespace of the container, such as `keep-id` under rootless Podman
    /// (ARC-host-ids-gated-per-engine); the engine's own where `None`.
    pub userns: Option<String>,
    /// The extra hosts, the host's network, the limit of processes, and the hostname
    /// (API-run-args-named-or-refused).
    pub run_args: brood_devcontainer::RunArgs,
    /// Host paths of devices the container is given, such as the GPU for the host's display
    /// (SEC-host-display-for-workspace §4).
    pub devices: Vec<String>,
    /// Groups the container's user joins, by number, or `keep-groups` under rootless Podman.
    pub group_add: Vec<String>,
    /// The security options of the container, such as `label=disable`
    /// (SEC-selinux-off-and-no-relabel).
    pub security_opt: Vec<String>,
}

/// The host path `mount` reaches, where it reaches one: the source of a bind, as written, or the
/// source of a volume that is an absolute path, which the engine mounts as it mounts a bind. A
/// named volume, an anonymous one, and a tmpfs reach none. A bind's source may still be no
/// absolute path; each caller decides what that means for it. The one rule of "a mount from the
/// host" for SELinux (SEC-selinux-off-and-no-relabel §1, §2), the home
/// (SEC-home-reached-by-named-folders §1), and the engine's socket (SEC-engine-socket-kept-out §1).
pub fn host_path(mount: &Mount) -> Option<&std::path::Path> {
    mount.host_path()
}

/// A mount's target without `.`, a doubled slash, and a trailing slash: two targets are one where
/// these are equal. The one rule for the place of a login (SEC-logins-host-or-none
/// §3) and for a Feature's mount against the Definition's (API-definition-subset-grown-by-adrs §11).
/// A `..` stays as written.
pub fn mount_target(target: &str) -> PathBuf {
    std::path::Path::new(target)
        .components()
        .filter(|c| *c != std::path::Component::CurDir)
        .collect()
}

/// Gives `spec` the security option `label=disable` where one of its mounts binds a host path and
/// the engine confines its containers by SELinux, and returns whether it did
/// (SEC-selinux-off-and-no-relabel §1).
pub(crate) async fn label_off_for_host_binds<B: Backend>(
    backend: &B,
    spec: &mut ContainerSpec,
) -> Result<bool, CoreError> {
    let from_host = |m: &Mount| host_path(m).is_some();
    let off = spec.mounts.iter().any(from_host) && backend.selinux().await?;
    if off {
        spec.security_opt.push("label=disable".into());
    }
    Ok(off)
}

/// A tar archive as the engine sends it.
pub type Archive = Pin<Box<dyn AsyncRead + Send>>;

/// A part of what a container wrote, and the stream it wrote it to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogPart {
    Stdout(Vec<u8>),
    Stderr(Vec<u8>),
}

/// The engine's time of a part of `Backend::follow_logs`, in nanoseconds since the Unix epoch,
/// and the part without it; `None` where the part begins with no such time.
///
/// Docker writes the time with `timestamps` as RFC 3339 in UTC with nine digits of a second, and a
/// space: `2026-12-22T10:00:00.123456789Z `. Fewer digits, none, and an offset such as `+01:00`
/// are read as well.
pub fn stamped(part: &[u8]) -> Option<(i128, &[u8])> {
    let end = part.iter().take(40).position(|b| *b == b' ')?;
    let time = std::str::from_utf8(&part[..end]).ok()?;
    Some((time_of(time)?, &part[end + 1..]))
}

/// The time RFC 3339 `time` names, in nanoseconds since the Unix epoch.
fn time_of(time: &str) -> Option<i128> {
    let b = time.as_bytes();
    let digits = |from: usize, to: usize| -> Option<i64> {
        let part = time.get(from..to)?;
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let (year, month, day) = (digits(0, 4)?, digits(5, 7)?, digits(8, 10)?);
    let (hour, minute, second) = (digits(11, 13)?, digits(14, 16)?, digits(17, 19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    let mut at = 19;
    let mut nanos: i128 = 0;
    if b[at] == b'.' {
        let start = at + 1;
        let end = start + b[start..].iter().take_while(|c| c.is_ascii_digit()).count();
        if end == start || end - start > 9 {
            return None;
        }
        nanos = i128::from(digits(start, end)?) * 10i128.pow(9 - (end - start) as u32);
        at = end;
    }
    let offset = match &time[at..] {
        "Z" => 0,
        zone if zone.len() == 6 && zone.as_bytes()[3] == b':' => {
            let sign = match zone.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            sign * (digits(at + 1, at + 3)? * 3600 + digits(at + 4, at + 6)? * 60)
        }
        _ => return None,
    };
    // Days since the Unix epoch of the civil date (Howard Hinnant's `days_from_civil`).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let seconds = days * 86_400 + hour * 3600 + minute * 60 + second - offset;
    Some(i128::from(seconds) * 1_000_000_000 + nanos)
}

/// What a container writes, as the engine streams it.
pub type LogStream = Pin<Box<dyn futures_util::Stream<Item = Result<LogPart, CoreError>> + Send>>;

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
    /// No Brood Server binary lies at the paths Brood tried, and none is embedded
    /// (OPS-server-embedded-in-brood §7).
    NoServerBinary(Vec<PathBuf>),
    /// Brood carries no Brood Server for this architecture (SEC-servers-placed-and-pruned §6).
    UnknownArchitecture(String),
    /// Reading a local file failed.
    Io(std::io::Error),
    /// A Git URL's Definition reaches what its start does not allow of the host
    /// (SEC-host-access-asked-each-start §5).
    HostAccess(Box<host_access::HostAccess>),
    /// A Git URL's Definition has a command for the host that its start does not allow
    /// (SEC-lifecycle-and-host-commands §4).
    HostCommand { file: PathBuf, command: String },
    /// A Definition reaches the host's login of each program in `logins`, which its Workspace does
    /// not get (SEC-logins-host-or-none §4); `message` says how and what to do.
    Logins {
        logins: Vec<claude::Login>,
        message: String,
    },
    /// A Git URL's container exposes its ports on the host's `addresses`, which its start does not
    /// allow (API-daemon-exposes-app-ports §15); `message` says what to do.
    Exposure {
        addresses: Vec<std::net::SocketAddr>,
        message: String,
    },
    /// A Git URL's Definition or container reaches the host's `ports`, which its start does not
    /// allow (SEC-host-ports-allowed-per-start §4); `message` says what to do.
    HostPorts { ports: Vec<u16>, message: String },
    /// A Workspace could not be named, started, or found; the text says why and what to do.
    Workspace(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(e) => write!(f, "the container engine failed: {e}"),
            Self::NoServerBinary(tried) => write!(
                f,
                "no Brood Server binary at {}, and this brood embeds none; build it with \
                 scripts/build-server.sh, or set BROOD_SERVER_DIR",
                tried
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
            Self::UnknownArchitecture(arch) => {
                write!(
                    f,
                    "brood carries no Brood Server for the architecture '{arch}'"
                )
            }
            Self::Io(e) => write!(f, "{e}"),
            Self::HostAccess(access) => write!(f, "{access}"),
            Self::HostCommand { file, .. } => write!(
                f,
                "{}: initializeCommand runs on the host, and brood runs it for a Git URL only on \
                 request (--allow-host-command, or allowHostCommand in the API); read the \
                 definition first. A clone into a host folder stays there. Where it has no container, or \
                 once brood rm removed it, brood up on that folder starts it as a local folder, whose \
                 definition runs commands on the host unasked",
                file.display()
            ),
            Self::Logins { message, .. }
            | Self::Exposure { message, .. }
            | Self::HostPorts { message, .. }
            | Self::Workspace(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for CoreError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeBackend;

    // Verifies: OPS-one-collector-shown-per-signal
    #[test]
    fn the_time_of_a_followed_line_is_read_as_the_engines_write_it() {
        // 2026-12-22T10:00:00Z is 1_797_933_600 seconds since the Unix epoch.
        let at = |s: i128, n: i128| s * 1_000_000_000 + n;
        let cases = [
            (
                "2026-12-22T10:00:00.123456789Z hello",
                Some((at(1_797_933_600, 123_456_789), "hello")),
            ),
            // Fewer digits of the second than Docker's nine, and none.
            (
                "2026-12-22T10:00:00.5Z a b",
                Some((at(1_797_933_600, 500_000_000), "a b")),
            ),
            ("2026-12-22T10:00:00Z ", Some((at(1_797_933_600, 0), ""))),
            (
                "2026-12-22T11:00:00.25+01:00 x",
                Some((at(1_797_933_600, 250_000_000), "x")),
            ),
            (
                "2026-12-22T08:30:00-01:30 x",
                Some((at(1_797_933_600, 0), "x")),
            ),
            ("1970-01-01T00:00:00Z x", Some((0, "x"))),
            ("2024-02-29T00:00:00Z x", Some((at(1_709_164_800, 0), "x"))),
            ("hello from the container", None),
            ("2026-12-22 10:00:00Z x", None),
            ("2026-12-22T10:00:00.1234567890Z x", None),
            ("2026-12-22T10:00:00 x", None),
        ];
        for (line, read) in cases {
            let read = read.map(|(time, text): (i128, &str)| (time, text.as_bytes()));
            assert_eq!(stamped(line.as_bytes()), read, "{line}");
        }
    }

    fn spec(mounts: Vec<Mount>) -> ContainerSpec {
        ContainerSpec {
            image: "alpine".into(),
            labels: HashMap::new(),
            env: Vec::new(),
            user: None,
            working_dir: "/".into(),
            entrypoint: Vec::new(),
            mounts,
            userns: None,
            run_args: brood_devcontainer::RunArgs::default(),
            devices: Vec::new(),
            group_add: Vec::new(),
            security_opt: Vec::new(),
        }
    }

    fn volume(source: &str) -> Mount {
        Mount {
            kind: MountKind::Volume,
            source: Some(source.into()),
            target: "/data".into(),
            read_only: false,
            subpath: None,
            tmpfs: Default::default(),
        }
    }

    #[test]
    fn a_bind_and_a_volume_named_by_an_absolute_path_reach_a_host_path_and_a_named_volume_none() {
        // Verifies: SEC-selinux-off-and-no-relabel SEC-logins-host-or-none
        let bind = Mount {
            kind: MountKind::Bind,
            ..volume("/home/me/src")
        };
        assert_eq!(host_path(&bind), Some(std::path::Path::new("/home/me/src")));
        assert_eq!(
            host_path(&volume("/srv/data")),
            Some(std::path::Path::new("/srv/data"))
        );
        assert_eq!(host_path(&volume("dc-projects")), None);
        let tmpfs = Mount {
            kind: MountKind::Tmpfs,
            source: None,
            ..volume("unused")
        };
        assert_eq!(host_path(&tmpfs), None);
    }

    #[tokio::test]
    async fn a_volume_named_by_an_absolute_path_counts_as_a_host_path_and_a_named_one_does_not() {
        // Verifies: SEC-selinux-off-and-no-relabel
        let backend = FakeBackend {
            selinux: true,
            ..Default::default()
        };
        let mut from_host = spec(vec![volume("/srv/data")]);
        assert!(
            label_off_for_host_binds(&backend, &mut from_host)
                .await
                .unwrap()
        );
        assert_eq!(from_host.security_opt, ["label=disable"]);
        let mut named = spec(vec![volume("dc-projects")]);
        assert!(
            !label_off_for_host_binds(&backend, &mut named)
                .await
                .unwrap()
        );
        assert!(named.security_opt.is_empty());
    }
}
