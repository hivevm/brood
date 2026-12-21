//! The placement of the Brood Server into a container and the start of its Exec Tunnel
//! (SEC-servers-placed-and-pruned, OPS-server-embedded-in-brood).

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::{Backend, CoreError, Tunnel};

/// The variable that tells the Brood Server which variables to remove from its environment;
/// `brood_server::UNSET_VARIABLE` reads it.
const UNSET_VARIABLE: &str = "BROOD_UNSET";

/// The version of this `brood`, which names the directory its Brood Server lies in.
pub const BROOD_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The byte a relay writes first: a Brood Server answered on its socket. Any other first byte, or
/// none, says that none did (API-server-relay-and-listen-ports §1, §4).
const RELAY_CONNECTED: u8 = 1;

/// Places the Brood Server of this version into `container`, starts it where none answers, and
/// returns an Exec Tunnel to it through a relay (API-server-relay-and-listen-ports §1, §4). The
/// server runs as the container's remote user and with its remote environment where its metadata
/// names them, and outlives the tunnel.
pub async fn open_tunnel<B: Backend>(
    backend: &B,
    container: &str,
    servers: &Servers,
) -> Result<Tunnel, CoreError> {
    // Two clients on this host, such as the CLI and the UI, place and start one after the other,
    // so that neither execs the binary while the other rewrites it.
    let _placing = placement_lock(container).await;
    let placed = place(backend, container, servers).await?;
    let relay = vec![placed.path.clone(), "relay".into()];
    let tunnel = backend
        .exec(&placed.id, relay.clone(), placed.user.clone(), Vec::new())
        .await?;
    if let Some(tunnel) = connected(tunnel).await {
        if placed.uploaded {
            prune(backend, &placed.id, &placed.path).await;
        }
        return Ok(tunnel);
    }
    backend
        .exec_detached(
            &placed.id,
            vec![placed.path.clone(), "serve".into()],
            placed.user.clone(),
            placed.env,
        )
        .await?;
    let mut waiting = relay;
    waiting.push("--wait".into());
    let tunnel = backend
        .exec(&placed.id, waiting, placed.user.clone(), Vec::new())
        .await?;
    let tunnel = connected(tunnel).await;
    if tunnel.is_some() {
        prune(backend, &placed.id, &placed.path).await;
    }
    tunnel.ok_or_else(|| {
        CoreError::Workspace(
            "the Brood Server did not start in the container; its relay names why on standard \
             error"
                .into(),
        )
    })
}

/// Runs `brood-server prune` as root, which removes the folders of old Brood Servers no process
/// runs from, once a binary was placed or a server started (G-20). A failure, as in an image whose
/// root is out of reach, is named on standard error and fails nothing.
async fn prune<B: Backend>(backend: &B, container: &str, path: &str) {
    let command = vec![path.to_string(), "prune".into()];
    let failed = match backend.run(container, command, Some("root".into())).await {
        Ok((0, _)) => return,
        Ok((code, output)) => format!("it ended with {code}: {}", output.trim()),
        Err(e) => e.to_string(),
    };
    eprintln!("brood: the folders of old Brood Servers in the container stay: {failed}");
}

/// The tunnel after the relay's first byte, where that byte says a server answered.
async fn connected(mut tunnel: Tunnel) -> Option<Tunnel> {
    use tokio::io::AsyncReadExt;
    let mut first = [0u8; 1];
    match tunnel.read_exact(&mut first).await {
        Ok(_) if first[0] == RELAY_CONNECTED => Some(tunnel),
        _ => None,
    }
}

/// How long a client waits for another that places into the same container.
const PLACEMENT_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// An exclusive lock of this host's user on placing a Brood Server into `container`, held until it
/// drops. Where the lock file cannot be opened, or another client holds it past
/// `PLACEMENT_WAIT`, placing goes on without it.
async fn placement_lock(container: &str) -> Option<std::fs::File> {
    use std::os::unix::fs::MetadataExt;
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    let name: String = container
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = std::env::temp_dir()
        .join(format!("brood-{uid}"))
        .join(format!("place-{name}.lock"));
    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(path.parent()?).ok()?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .ok()?;
        let started = std::time::Instant::now();
        while started.elapsed() < PLACEMENT_WAIT {
            match file.try_lock() {
                Ok(()) => return Some(file),
                Err(std::fs::TryLockError::WouldBlock) => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(std::fs::TryLockError::Error(_)) => return None,
            }
        }
        None
    })
    .await
    .ok()?
}

/// Ends the Brood Server that runs in `container`, whatever its version, with every Session it
/// holds. The next tunnel starts the Brood Server of this version
/// (API-server-relay-and-listen-ports §9).
pub async fn restart_server<B: Backend>(
    backend: &B,
    container: &str,
    servers: &Servers,
) -> Result<(), CoreError> {
    let _placing = placement_lock(container).await;
    let placed = place(backend, container, servers).await?;
    let (code, output) = backend
        .run(
            &placed.id,
            vec![placed.path.clone(), "stop".into()],
            placed.user,
        )
        .await?;
    if code != 0 {
        return Err(CoreError::Workspace(format!(
            "the Brood Server could not be stopped: {}",
            output.trim()
        )));
    }
    Ok(())
}

/// A container with the Brood Server of this version placed in it.
struct Placed {
    /// The path of the binary in the container.
    path: String,
    /// Whether this placement uploaded the binary, as for a new version.
    uploaded: bool,
    id: String,
    user: Option<String>,
    /// The remote environment, as `NAME=value` pairs, with the names to unset in one variable.
    env: Vec<String>,
}

/// Uploads the Brood Server of this version and the directory of its sockets into `container`.
async fn place<B: Backend>(
    backend: &B,
    container: &str,
    servers: &Servers,
) -> Result<Placed, CoreError> {
    let info = backend.inspect(container).await?;
    let target = target_for(&info.architecture)?;
    let bytes = servers.binary(target)?;
    // The path names the binary's digest, so a binary of its size there is this binary, and it
    // stays, so that no exec of it meets a rewrite (SEC-servers-placed-and-pruned §2, §3). An
    // engine without the stat is asked for the bytes (§4).
    let path = placed_path(BROOD_VERSION, &digest(&bytes));
    let same = match backend.file_size(&info.id, &path).await {
        Ok(size) => size == Some(bytes.len() as u64),
        Err(_) => {
            backend
                .download(&info.id, &path)
                .await?
                .as_deref()
                .and_then(file_in_archive)
                .as_deref()
                == Some(&bytes[..])
        }
    };
    if !same {
        backend.upload(&info.id, archive(&path, &bytes)?).await?;
    }
    let uploaded = !same;
    let mut env = Vec::new();
    let mut unset = Vec::new();
    // `${containerEnv:...}` is read from the container's own environment as each server starts
    // (API-container-env-in-remote-env §3). Where the engine named none, a variable of it is
    // refused rather than read as unset: `PATH` would lose the image's.
    let asked = std::cell::Cell::new(false);
    let lookup = |name: &str| {
        asked.set(true);
        info.container_env
            .as_ref()?
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    for (name, value) in &info.remote_env {
        match value {
            Some(value) => {
                let value = brood_devcontainer::container_substitute(value, &lookup);
                if asked.get() && info.container_env.is_none() {
                    return Err(CoreError::Workspace(format!(
                        "remoteEnv: {name} reads ${{containerEnv:...}}, but the engine names no \
                         environment of the container {}",
                        info.id
                    )));
                }
                env.push(format!("{name}={value}"));
            }
            None => unset.push(name.clone()),
        }
    }
    // Not every engine reads a bare name in an exec's environment as an unset, so the server
    // removes these itself.
    if !unset.is_empty() {
        env.push(format!("{UNSET_VARIABLE}={}", unset.join(",")));
    }
    Ok(Placed {
        uploaded,
        path,
        id: info.id,
        user: info.remote_user,
        env,
    })
}

/// The Rust target of the Brood Server for an architecture as the engine names it.
pub fn target_for(architecture: &str) -> Result<&'static str, CoreError> {
    match architecture {
        "amd64" | "x86_64" => Ok("x86_64-unknown-linux-musl"),
        "arm64" | "aarch64" => Ok("aarch64-unknown-linux-musl"),
        other => Err(CoreError::UnknownArchitecture(other.to_string())),
    }
}

/// Each target and its Brood Server as embedded at the build: both where
/// `BROOD_EMBED_SERVER_DIR` was set, none otherwise (OPS-server-embedded-in-brood §5).
const EMBEDDED: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/servers.rs"));

/// Where `brood` takes the Brood Server of a target from, the first that holds it
/// (OPS-server-embedded-in-brood §6): a directory named at run time, the binaries embedded at the
/// build, and the directory beside `brood`.
#[derive(Clone)]
pub struct Servers {
    named: Option<PathBuf>,
    embedded: &'static [(&'static str, &'static [u8])],
    beside: Option<PathBuf>,
}

impl Servers {
    /// Only the binaries under `dir`, as `<dir>/<target>/brood-server`: a test names a build so.
    pub fn in_dir(dir: impl Into<PathBuf>) -> Self {
        Self {
            named: Some(dir.into()),
            embedded: &[],
            beside: None,
        }
    }

    /// The binary for `target`, from the first place that holds it; where none does, an error
    /// that names each path tried and says that none is embedded (OPS-server-embedded-in-brood §7).
    pub(crate) fn binary(&self, target: &str) -> Result<Cow<'static, [u8]>, CoreError> {
        let mut tried = Vec::new();
        if let Some(bytes) = read(self.named.as_deref(), target, &mut tried)? {
            return Ok(Cow::Owned(bytes));
        }
        if let Some((_, bytes)) = self.embedded.iter().find(|(t, _)| *t == target) {
            return Ok(Cow::Borrowed(bytes));
        }
        if let Some(bytes) = read(self.beside.as_deref(), target, &mut tried)? {
            return Ok(Cow::Owned(bytes));
        }
        Err(CoreError::NoServerBinary(tried))
    }
}

impl std::fmt::Debug for Servers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let embedded: Vec<&str> = self.embedded.iter().map(|(t, _)| *t).collect();
        f.debug_struct("Servers")
            .field("named", &self.named)
            .field("embedded", &embedded)
            .field("beside", &self.beside)
            .finish()
    }
}

/// The Brood Servers of this `brood`: `BROOD_SERVER_DIR` where it is set, the binaries embedded,
/// and the folder `brood-server` beside the running binary (OPS-server-embedded-in-brood §6).
pub fn servers() -> Result<Servers, CoreError> {
    let exe = std::env::current_exe().map_err(CoreError::Io)?;
    Ok(Servers {
        named: std::env::var_os("BROOD_SERVER_DIR").map(PathBuf::from),
        embedded: EMBEDDED,
        beside: Some(exe.parent().unwrap_or(Path::new(".")).join("brood-server")),
    })
}

/// The bytes of the binary for `target` in the server directory `dir`, where one is named and
/// holds it; the path of a binary that is missing goes into `tried`.
fn read(
    dir: Option<&Path>,
    target: &str,
    tried: &mut Vec<PathBuf>,
) -> Result<Option<Vec<u8>>, CoreError> {
    let Some(dir) = dir else { return Ok(None) };
    let binary = server_binary(dir, target);
    match std::fs::read(&binary) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tried.push(binary);
            Ok(None)
        }
        Err(e) => Err(CoreError::Io(e)),
    }
}

/// The binary for `target` in a server directory.
pub(crate) fn server_binary(server_dir: &Path, target: &str) -> PathBuf {
    server_dir.join(target).join("brood-server")
}

/// The first 16 hexadecimal digits of the SHA-256 of `binary`.
fn digest(binary: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(binary)
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Where the Brood Server of `version` and `digest` lies in a container
/// (SEC-servers-placed-and-pruned §2).
fn placed_path(version: &str, digest: &str) -> String {
    format!("/opt/brood/{version}-{digest}/brood-server")
}

/// The directory in which each user's Brood Server makes the directory of its socket:
/// `brood_server::daemon::RUN_DIR`, open to every user as `/tmp` is
/// (API-server-relay-and-listen-ports §2).
const RUN_DIR: &str = "run/brood/";

/// The content of the first file in a tar archive, as the engine's archive API sends one file.
pub(crate) fn file_in_archive(archive: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut archive = tar::Archive::new(archive);
    let mut entry = archive.entries().ok()?.next()?.ok()?;
    let mut content = Vec::new();
    entry.read_to_end(&mut content).ok()?;
    Some(content)
}

/// Adds `binary` at `path`, relative to the root, for root and every user to run.
pub(crate) fn executable(
    builder: &mut tar::Builder<Vec<u8>>,
    path: &str,
    binary: &[u8],
) -> std::io::Result<()> {
    // Every numeric field is set: a header left empty in one, as a new header leaves the owner,
    // is no number to a strict reader.
    let mut header = tar::Header::new_gnu();
    header.set_size(binary.len() as u64);
    header.set_mode(0o755);
    header.set_uid(0);
    header.set_gid(0);
    header.set_mtime(0);
    header.set_cksum();
    builder.append_data(&mut header, path, binary)
}

/// A tar archive that holds the binary at its placed path, relative to the root, executable, and
/// the directory of the sockets, owned by root with the mode `1777`.
fn archive(placed: &str, binary: &[u8]) -> Result<Vec<u8>, CoreError> {
    let mut builder = tar::Builder::new(Vec::new());
    directory(&mut builder, RUN_DIR, 0o1777)?;
    // The directories above the binary that Brood owns, each named: an engine need not make the
    // parents of an entry, as Kiri does not. `/opt` itself is the image's, and keeps its mode.
    let path = placed.trim_start_matches('/');
    let folder = path.trim_end_matches("brood-server");
    directory(&mut builder, "opt/brood/", 0o755)?;
    directory(&mut builder, folder, 0o755)?;
    executable(&mut builder, path, binary).map_err(CoreError::Io)?;
    builder.into_inner().map_err(CoreError::Io)
}

/// Appends a directory owned by root with `mode`.
fn directory(builder: &mut tar::Builder<Vec<u8>>, path: &str, mode: u32) -> Result<(), CoreError> {
    let mut dir = tar::Header::new_gnu();
    dir.set_entry_type(tar::EntryType::Directory);
    dir.set_size(0);
    dir.set_mode(mode);
    dir.set_uid(0);
    dir.set_gid(0);
    dir.set_mtime(0);
    dir.set_cksum();
    builder
        .append_data(&mut dir, path, std::io::empty())
        .map_err(CoreError::Io)
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-servers-placed-and-pruned OPS-server-embedded-in-brood
    //! Verifies: ARC-backends-open-to-new-operations
    //! Verifies: API-server-relay-and-listen-ports
    //! Verifies: API-subset-grown-by-accepted-adrs
    use super::*;
    use crate::ContainerInfo;
    use crate::fake::FakeBackend;

    fn backend(architecture: &str, remote_user: Option<&str>) -> FakeBackend {
        FakeBackend {
            info: ContainerInfo {
                id: "c0ffee".into(),
                architecture: architecture.into(),
                remote_user: remote_user.map(String::from),
                remote_env: Vec::new(),
                container_env: Some(Vec::new()),
                working_dir: String::new(),
                forward_ports: Vec::new(),
                ports_attributes: Default::default(),
                host_network: false,
                labels: Default::default(),
            },
            ..Default::default()
        }
    }

    /// A server directory with a fake binary for x86_64.
    fn server_dir_with_binary(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("brood-core-test-{name}-{}", std::process::id()));
        let binary = server_binary(&dir, "x86_64-unknown-linux-musl");
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        std::fs::write(&binary, b"\x7fELF fake").unwrap();
        dir
    }

    #[tokio::test]
    async fn places_the_binary_of_this_version_and_starts_it_as_the_remote_user() {
        let backend = backend("amd64", Some("vscode"));
        backend.relay_answers.lock().unwrap().push_back(0);
        let dir = server_dir_with_binary("place");
        open_tunnel(&backend, "my-container", &Servers::in_dir(&dir))
            .await
            .expect("tunnel");

        let uploads = backend.uploads.lock().unwrap();
        let mut archive = tar::Archive::new(&uploads[0][..]);
        let entries: Vec<(String, u32, u64)> = archive
            .entries()
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                let path = e.path().unwrap().to_str().unwrap().to_string();
                (path, e.header().mode().unwrap(), e.header().uid().unwrap())
            })
            .collect();
        // The folder names the version and the first 16 hexadecimal digits of the binary's
        // SHA-256 (SEC-servers-placed-and-pruned §2).
        let digest = "05067a1051ea4cc8";
        assert_eq!(super::digest(b"\x7fELF fake"), digest);
        let folder = format!("opt/brood/{BROOD_VERSION}-{digest}/");
        let expected = format!("{folder}brood-server");
        // The directory of the sockets, then each directory above the binary that Brood owns,
        // then the binary; `/opt` itself stays the image's.
        assert_eq!(
            entries,
            [
                ("run/brood/".to_string(), 0o1777, 0),
                ("opt/brood/".to_string(), 0o755, 0),
                (folder, 0o755, 0),
                (expected.clone(), 0o755, 0),
            ]
        );

        // The relay finds no server, so the server starts detached, as the remote user, and a
        // relay that waits for it is the tunnel (API-server-relay-and-listen-ports §1, §4).
        let detached = backend.detached.lock().unwrap();
        assert_eq!(detached[0].0, vec![format!("/{expected}"), "serve".into()]);
        assert_eq!(detached[0].1.as_deref(), Some("vscode"));
        let execs = backend.execs.lock().unwrap();
        assert_eq!(execs[0].0, vec![format!("/{expected}"), "relay".into()]);
        assert_eq!(execs[0].1.as_deref(), Some("vscode"));
        assert_eq!(
            execs[1].0,
            vec![format!("/{expected}"), "relay".into(), "--wait".into()]
        );
        // Once the server answers, the folders of old servers go, as root (G-20).
        let runs = backend.runs.lock().unwrap();
        let prune: Vec<_> = runs
            .iter()
            .filter(|r| r.0.last().map(String::as_str) == Some("prune"))
            .collect();
        assert_eq!(prune.len(), 1, "{runs:?}");
        assert_eq!(prune[0].0, vec![format!("/{expected}"), "prune".into()]);
        assert_eq!(prune[0].1.as_deref(), Some("root"));
    }

    #[tokio::test]
    async fn a_prune_that_fails_fails_no_tunnel_and_a_placed_running_server_prunes_nothing() {
        //! Verifies: G-20 SEC-servers-placed-and-pruned
        let failing = backend("amd64", Some("vscode"));
        failing.relay_answers.lock().unwrap().push_back(0);
        // The root of the image is out of reach, as a rootless engine may have it.
        failing
            .run_answers
            .lock()
            .unwrap()
            .push(("prune".into(), 126, "permission denied".into()));
        let dir = server_dir_with_binary("prune-fails");
        open_tunnel(&failing, "my-container", &Servers::in_dir(&dir))
            .await
            .expect("the tunnel opens");
        assert_eq!(
            failing
                .runs
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.0.last().map(String::as_str) == Some("prune"))
                .count(),
            1
        );

        // The binary lies there and its server answers: nothing was placed or started, and
        // nothing is pruned.
        let placed = backend("amd64", Some("vscode"));
        placed.files.lock().unwrap().insert(
            placed_path(BROOD_VERSION, &digest(b"\x7fELF fake")),
            one_file(b"\x7fELF fake"),
        );
        placed.relay_answers.lock().unwrap().push_back(1);
        open_tunnel(&placed, "my-container", &Servers::in_dir(&dir))
            .await
            .expect("the tunnel opens");
        assert!(
            !placed
                .runs
                .lock()
                .unwrap()
                .iter()
                .any(|r| r.0.last().map(String::as_str) == Some("prune"))
        );
    }

    #[tokio::test]
    async fn a_second_client_waits_for_the_placement_of_the_first() {
        let first = placement_lock("lock-test").await.expect("a lock");
        let waited = tokio::spawn(async {
            let started = std::time::Instant::now();
            let _second = placement_lock("lock-test").await.expect("a lock");
            started.elapsed()
        });
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        drop(first);
        let waited = waited.await.unwrap();
        assert!(
            waited >= std::time::Duration::from_millis(150),
            "{waited:?}"
        );
        // Another container's lock is another file.
        let _other = placement_lock("lock-test-other").await.expect("a lock");
    }

    #[tokio::test]
    async fn a_running_server_is_reached_without_a_start() {
        let backend = backend("amd64", None);
        backend
            .relay_answers
            .lock()
            .unwrap()
            .push_back(RELAY_CONNECTED);
        let dir = server_dir_with_binary("running");
        open_tunnel(&backend, "c", &Servers::in_dir(&dir))
            .await
            .expect("tunnel");
        assert!(
            backend.detached.lock().unwrap().is_empty(),
            "started a server"
        );
        assert_eq!(backend.execs.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_server_that_does_not_start_is_named() {
        let backend = backend("amd64", None);
        backend.relay_answers.lock().unwrap().extend([0, 0]);
        let dir = server_dir_with_binary("no-start");
        let error = match open_tunnel(&backend, "c", &Servers::in_dir(&dir)).await {
            Ok(_) => panic!("a tunnel without a server"),
            Err(e) => e,
        };
        assert!(error.to_string().contains("did not start"), "{error}");
    }

    #[tokio::test]
    async fn a_placed_binary_of_the_size_at_its_digests_path_stays_without_a_download() {
        let backend = backend("amd64", None);
        let dir = server_dir_with_binary("same");
        let path = placed_path(BROOD_VERSION, &digest(b"\x7fELF fake"));
        backend
            .files
            .lock()
            .unwrap()
            .insert(path.clone(), one_file(b"\x7fELF fake"));
        open_tunnel(&backend, "c", &Servers::in_dir(&dir))
            .await
            .expect("tunnel");
        assert!(backend.uploads.lock().unwrap().is_empty(), "uploaded again");
        assert!(
            backend.downloads.lock().unwrap().is_empty(),
            "downloaded it"
        );

        // Another size at that path is uploaded over, without a download.
        backend
            .files
            .lock()
            .unwrap()
            .insert(path, one_file(b"short"));
        open_tunnel(&backend, "c", &Servers::in_dir(&dir))
            .await
            .expect("tunnel");
        assert_eq!(backend.uploads.lock().unwrap().len(), 1);
        assert!(
            backend.downloads.lock().unwrap().is_empty(),
            "downloaded it"
        );
    }

    #[tokio::test]
    async fn an_engine_without_the_stat_is_asked_for_the_bytes() {
        let mut backend = backend("amd64", None);
        backend.stat_fails = true;
        let dir = server_dir_with_binary("no-stat");
        let path = placed_path(BROOD_VERSION, &digest(b"\x7fELF fake"));
        backend
            .files
            .lock()
            .unwrap()
            .insert(path.clone(), one_file(b"\x7fELF fake"));
        open_tunnel(&backend, "c", &Servers::in_dir(&dir))
            .await
            .expect("tunnel");
        assert_eq!(
            *backend.downloads.lock().unwrap(),
            std::slice::from_ref(&path)
        );
        assert!(backend.uploads.lock().unwrap().is_empty(), "uploaded again");

        backend
            .files
            .lock()
            .unwrap()
            .insert(path, one_file(b"other bytes"));
        open_tunnel(&backend, "c", &Servers::in_dir(&dir))
            .await
            .expect("tunnel");
        assert_eq!(backend.uploads.lock().unwrap().len(), 1);
    }

    /// The engine's archive of one file, which holds that file alone.
    fn one_file(content: &[u8]) -> Vec<u8> {
        let mut one = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_cksum();
        one.append_data(&mut header, "brood-server", content)
            .unwrap();
        one.into_inner().unwrap()
    }

    #[tokio::test]
    async fn a_restart_stops_the_running_server_by_the_binary_of_this_version() {
        let backend = backend("amd64", Some("vscode"));
        let dir = server_dir_with_binary("restart");
        restart_server(&backend, "c", &Servers::in_dir(&dir))
            .await
            .expect("restart");
        let runs = backend.runs.lock().unwrap();
        let stop = runs.last().expect("a run");
        assert_eq!(
            stop.0,
            vec![
                placed_path(BROOD_VERSION, &digest(b"\x7fELF fake")),
                "stop".into()
            ]
        );
        assert_eq!(stop.1.as_deref(), Some("vscode"));
        assert!(
            backend.detached.lock().unwrap().is_empty(),
            "started a server"
        );
    }

    #[tokio::test]
    async fn the_server_starts_with_the_remote_environment_of_the_label() {
        let mut backend = backend("amd64", None);
        backend.info.remote_env = vec![
            ("A".into(), Some("1".into())),
            ("B".into(), None),
            ("C".into(), None),
        ];
        backend.relay_answers.lock().unwrap().push_back(0);
        let dir = server_dir_with_binary("env");
        open_tunnel(&backend, "c", &Servers::in_dir(&dir))
            .await
            .expect("tunnel");
        assert_eq!(
            backend.detached.lock().unwrap()[0].2,
            ["A=1", "BROOD_UNSET=B,C"]
        );
    }

    // Verifies: API-container-env-in-remote-env G-24
    #[tokio::test]
    async fn the_remote_environment_reads_the_containers_own() {
        let mut backend = backend("amd64", None);
        backend.info.container_env = Some(vec![
            ("PATH".into(), "/usr/bin:/bin".into()),
            ("EMPTY".into(), String::new()),
        ]);
        backend.info.remote_env = vec![
            (
                "PATH".into(),
                Some("${containerEnv:PATH}:/home/vscode/.bun/bin".into()),
            ),
            (
                "D".into(),
                Some("${containerEnv:NONE:x}|${containerEnv:NONE}|${containerEnv:EMPTY:y}".into()),
            ),
        ];
        backend.relay_answers.lock().unwrap().push_back(0);
        let dir = server_dir_with_binary("container-env");
        open_tunnel(&backend, "c", &Servers::in_dir(&dir))
            .await
            .expect("tunnel");
        assert_eq!(
            backend.detached.lock().unwrap()[0].2,
            ["PATH=/usr/bin:/bin:/home/vscode/.bun/bin", "D=x||"]
        );
    }

    // Verifies: API-container-env-in-remote-env G-24
    #[tokio::test]
    async fn a_container_env_variable_is_refused_where_the_engine_names_no_environment() {
        let mut backend = backend("amd64", None);
        backend.info.container_env = None;
        backend.info.remote_env = vec![("PATH".into(), Some("${containerEnv:PATH}:/x".into()))];
        backend.relay_answers.lock().unwrap().push_back(0);
        let dir = server_dir_with_binary("no-env");
        let error = match open_tunnel(&backend, "c", &Servers::in_dir(&dir)).await {
            Ok(_) => panic!("started a server without the container's environment"),
            Err(e) => e,
        };
        assert!(error.to_string().contains("remoteEnv: PATH"), "{error}");
        assert!(backend.detached.lock().unwrap().is_empty());
    }

    /// The x86_64 binary of a fake build that embedded one.
    const EMBEDDED_FAKE: &[(&str, &[u8])] = &[("x86_64-unknown-linux-musl", b"\x7fELF embedded")];

    /// A server directory that holds `content` as the x86_64 binary.
    fn server_dir_holding(name: &str, content: &[u8]) -> PathBuf {
        let dir = server_dir_with_binary(name);
        std::fs::write(server_binary(&dir, "x86_64-unknown-linux-musl"), content).unwrap();
        dir
    }

    #[test]
    fn the_named_directory_comes_first_then_the_embedded_binary_then_the_one_beside() {
        let target = "x86_64-unknown-linux-musl";
        let named = server_dir_holding("order-named", b"named");
        let beside = server_dir_holding("order-beside", b"beside");
        let nowhere =
            std::env::temp_dir().join(format!("brood-core-nowhere-{}", std::process::id()));
        let servers = |named: &Path, embedded| Servers {
            named: Some(named.to_path_buf()),
            embedded,
            beside: Some(beside.clone()),
        };
        assert_eq!(
            &*servers(&named, EMBEDDED_FAKE).binary(target).unwrap(),
            b"named"
        );
        assert_eq!(
            &*servers(&nowhere, EMBEDDED_FAKE).binary(target).unwrap(),
            b"\x7fELF embedded"
        );
        assert_eq!(&*servers(&nowhere, &[]).binary(target).unwrap(), b"beside");
    }

    #[tokio::test]
    async fn an_embedded_binary_is_placed_with_no_directory_beside() {
        let backend = backend("amd64", None);
        backend.relay_answers.lock().unwrap().push_back(0);
        let nowhere = std::env::temp_dir().join(format!("brood-core-none-{}", std::process::id()));
        let servers = Servers {
            named: None,
            embedded: EMBEDDED_FAKE,
            beside: Some(nowhere),
        };
        open_tunnel(&backend, "c", &servers).await.expect("tunnel");
        let path = placed_path(BROOD_VERSION, &digest(b"\x7fELF embedded"));
        let uploads = backend.uploads.lock().unwrap();
        let mut archive = tar::Archive::new(&uploads[0][..]);
        let mut binary = archive
            .entries()
            .unwrap()
            .map(|e| e.unwrap())
            .find(|e| e.path().unwrap().to_str() == path.strip_prefix('/'))
            .expect("the binary at the path of its digest");
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut binary, &mut bytes).unwrap();
        assert_eq!(bytes, b"\x7fELF embedded");
    }

    #[tokio::test]
    async fn a_missing_binary_names_each_path_tried_and_that_none_is_embedded() {
        let backend = backend("arm64", None);
        let named = server_dir_with_binary("missing");
        let beside = server_dir_with_binary("missing-beside");
        let servers = Servers {
            named: Some(named.clone()),
            embedded: EMBEDDED_FAKE,
            beside: Some(beside.clone()),
        };
        let error = match open_tunnel(&backend, "c", &servers).await {
            Ok(_) => panic!("placed a binary that does not exist"),
            Err(e) => e.to_string(),
        };
        for dir in [&named, &beside] {
            let tried = server_binary(dir, "aarch64-unknown-linux-musl");
            assert!(error.contains(&tried.display().to_string()), "{error}");
        }
        assert!(error.contains("embeds none"), "{error}");
    }

    #[test]
    fn an_unknown_architecture_is_named() {
        let error = target_for("riscv64").unwrap_err();
        assert!(error.to_string().contains("riscv64"));
    }

    #[test]
    fn the_servers_of_brood_are_the_variables_the_embedded_and_those_beside_brood() {
        // One test owns the variable, so no other test races it.
        unsafe { std::env::remove_var("BROOD_SERVER_DIR") };
        let beside = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("brood-server");
        let found = servers().unwrap();
        assert_eq!(found.named, None);
        assert_eq!(found.beside, Some(beside));
        assert_eq!(found.embedded, EMBEDDED);
        unsafe { std::env::set_var("BROOD_SERVER_DIR", "/srv/brood") };
        assert_eq!(servers().unwrap().named, Some(PathBuf::from("/srv/brood")));
        unsafe { std::env::remove_var("BROOD_SERVER_DIR") };
        assert_eq!(
            server_binary(Path::new("/srv/brood"), "x86_64-unknown-linux-musl"),
            PathBuf::from("/srv/brood/x86_64-unknown-linux-musl/brood-server")
        );
    }

    #[test]
    fn a_build_without_the_variable_embeds_nothing() {
        if option_env!("BROOD_EMBED_SERVER_DIR").is_none() {
            assert!(EMBEDDED.is_empty());
        }
    }

    #[test]
    #[ignore = "needs a build with BROOD_EMBED_SERVER_DIR, which scripts/check-integration.sh sets"]
    fn a_build_with_the_variable_finds_both_servers_embedded_with_no_directory_beside() {
        let Some(dir) = option_env!("BROOD_EMBED_SERVER_DIR") else {
            panic!("built without BROOD_EMBED_SERVER_DIR; run scripts/check-integration.sh");
        };
        let nowhere = std::env::temp_dir().join(format!("brood-core-bare-{}", std::process::id()));
        let servers = Servers {
            named: None,
            embedded: EMBEDDED,
            beside: Some(nowhere),
        };
        for target in ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"] {
            let built = std::fs::read(server_binary(Path::new(dir), target)).unwrap();
            assert_eq!(*servers.binary(target).unwrap(), built[..], "{target}");
        }
    }
}
