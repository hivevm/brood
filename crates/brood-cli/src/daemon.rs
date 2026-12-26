//! The host's `brood daemon`: one per user, on a Unix socket in a directory of the user's own,
//! holding the forwards of every running Workspace until it is stopped
//! (API-daemon-exposes-app-ports).
//!
//! Its clients send one line, `status` or `stop`, and read one line back: the [`Status`] as JSON,
//! or the same before the daemon ends.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use brood_core::Backend;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

use brood_api::{Forwards, Holder};

/// The socket's name in the daemon's directory (§8).
pub const SOCKET: &str = "daemon.sock";
/// The lock the one daemon of a user holds while it runs (§8).
const LOCK: &str = "daemon.lock";
/// Where a daemon started on demand writes its lines.
pub const LOG: &str = "daemon.log";

/// How long a client waits for the daemon's answer.
const ANSWER_WAIT: Duration = Duration::from_secs(5);

/// The daemon's directory: `$XDG_RUNTIME_DIR/brood`, or `/tmp/brood-<uid>` where that variable is
/// unset, empty, relative, or no UTF-8, as `xdg::runtime` reads it (§8;
/// SEC-host-paths-as-kernel-resolves §2).
pub fn dir_of(runtime: Option<&std::ffi::OsStr>, uid: u32) -> PathBuf {
    let runtime = runtime.and_then(|r| r.to_str()).map(String::from);
    let env = |name: &str| {
        (name == "XDG_RUNTIME_DIR")
            .then(|| runtime.clone())
            .flatten()
    };
    match brood_core::xdg::runtime(&env) {
        Some(runtime) => runtime.join("brood"),
        None => PathBuf::from(format!("/tmp/brood-{uid}")),
    }
}

/// The daemon's directory of this process's user, created with the mode `0700`, and refused where
/// it belongs to another user or has another mode, as the Brood Server refuses its own (§8).
pub fn dir() -> Result<PathBuf, String> {
    let uid = rustix::process::getuid().as_raw();
    let dir = dir_of(std::env::var_os("XDG_RUNTIME_DIR").as_deref(), uid);
    private_dir(&dir, uid)?;
    Ok(dir)
}

/// Creates `dir` with the mode `0700` where it is missing, and refuses one that is no directory,
/// belongs to another user than `uid`, or has another mode, since another user could have made
/// it to reach the socket (§8).
pub fn private_dir(dir: &Path, uid: u32) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(format!("cannot create {}: {e}", dir.display())),
    }
    let meta = std::fs::symlink_metadata(dir)
        .map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    if !meta.file_type().is_dir() {
        return Err(format!("{} is no directory", dir.display()));
    }
    if meta.uid() != uid {
        return Err(format!(
            "{} belongs to the user {}, not to {uid}",
            dir.display(),
            meta.uid()
        ));
    }
    let mode = meta.mode() & 0o7777;
    if mode != 0o700 {
        return Err(format!("{} has the mode {mode:o}, not 700", dir.display()));
    }
    Ok(())
}

/// The lock of the daemon in `dir`, or `None` where another process holds it. It lasts as long as
/// the file stays open (§8).
fn lock(dir: &Path) -> std::io::Result<Option<std::fs::File>> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dir.join(LOCK))?;
    match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(Some(file)),
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// What a daemon reports: its process, its version, and the forwards it holds (§11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub pid: u32,
    pub version: String,
    pub forwards: Forwards,
}

/// Runs the daemon in `dir`: takes its lock, listens on its socket, and holds the forwards of
/// `holder` until a client sends `stop`. Returns `false` at once where another daemon holds the
/// lock, so that two starts end with one (§8). Every forward closes when it returns.
pub async fn run<B: Backend + 'static>(dir: &Path, holder: Arc<Holder<B>>) -> Result<bool, String> {
    let Some(_lock) = lock(dir).map_err(|e| format!("cannot lock {}: {e}", dir.display()))? else {
        return Ok(false);
    };
    let socket = dir.join(SOCKET);
    // A daemon that was killed leaves its socket behind; the lock says no one serves it.
    match std::fs::remove_file(&socket) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("cannot remove {}: {e}", socket.display())),
    }
    let listener = UnixListener::bind(&socket)
        .map_err(|e| format!("cannot listen on {}: {e}", socket.display()))?;
    // The holding ends with this function: aborting its task aborts the task of each Workspace,
    // which closes its listeners.
    let holding = tokio::spawn(Arc::clone(&holder).hold());
    let _abort = AbortOnDrop(holding);
    // Each client is answered on a task of its own, so that a silent one holds up no other; a
    // `stop` ends the loop.
    let (stopping, mut stopped) = tokio::sync::mpsc::channel::<()>(1);
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                let holder = Arc::clone(&holder);
                let stopping = stopping.clone();
                tokio::spawn(async move {
                    if answer(stream, &holder).await {
                        let _ = stopping.send(()).await;
                    }
                });
            }
            Some(()) = stopped.recv() => {
                let _ = std::fs::remove_file(&socket);
                return Ok(true);
            }
        }
    }
}

/// Aborts a task when dropped.
struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Answers one client, and says whether it asked the daemon to stop.
async fn answer<B: Backend + 'static>(stream: UnixStream, holder: &Holder<B>) -> bool {
    let (reading, mut writing) = stream.into_split();
    let mut line = String::new();
    let mut reading = BufReader::new(reading);
    let read = tokio::time::timeout(ANSWER_WAIT, reading.read_line(&mut line));
    if !matches!(read.await, Ok(Ok(_))) {
        return false;
    }
    let request = line.trim();
    if request != "status" && request != "stop" {
        let _ = writing.write_all(b"{\"error\":\"status or stop\"}\n").await;
        return false;
    }
    let status = Status {
        pid: std::process::id(),
        version: brood_core::BROOD_VERSION.to_string(),
        forwards: holder.forwards_now(),
    };
    let mut text = serde_json::to_string(&status).unwrap_or_default();
    text.push('\n');
    let _ = writing.write_all(text.as_bytes()).await;
    request == "stop"
}

/// Sends `request` to the daemon in `dir`, and returns its answer, or `None` where no daemon
/// answers.
async fn ask(dir: &Path, request: &str) -> Option<Status> {
    let exchange = async {
        let stream = UnixStream::connect(dir.join(SOCKET)).await.ok()?;
        let (reading, mut writing) = stream.into_split();
        writing
            .write_all(format!("{request}\n").as_bytes())
            .await
            .ok()?;
        let mut line = String::new();
        BufReader::new(reading).read_line(&mut line).await.ok()?;
        serde_json::from_str(&line).ok()
    };
    tokio::time::timeout(ANSWER_WAIT, exchange).await.ok()?
}

/// The status of the daemon in `dir`, or `None` where none answers (§11).
pub async fn status(dir: &Path) -> Option<Status> {
    ask(dir, "status").await
}

/// Stops the daemon in `dir`, which closes every forward it holds, and returns the status it had;
/// `None` where none answers (§11).
pub async fn stop(dir: &Path) -> Option<Status> {
    ask(dir, "stop").await
}

/// How long a start on demand waits for the new daemon to answer.
const START_WAIT: Duration = Duration::from_secs(10);

/// Starts `brood daemon` as a process of its own, in a session of its own so that it outlives the
/// terminal, where no daemon of this version answers in `dir`, and waits until one answers (§10).
/// A daemon of another version is stopped first. Returns the status of the daemon that runs, and
/// whether this call started it.
pub async fn ensure(dir: &Path) -> Result<(Status, bool), String> {
    match status(dir).await {
        Some(running) if running.version == brood_core::BROOD_VERSION => {
            return Ok((running, false));
        }
        Some(_) => {
            stop(dir).await;
            let deadline = tokio::time::Instant::now() + START_WAIT;
            while status(dir).await.is_some() && tokio::time::Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
        None => {}
    }
    let exe = std::env::current_exe().map_err(|e| format!("cannot find brood itself: {e}"))?;
    let log_path = dir.join(LOG);
    let log = {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&log_path)
            .map_err(|e| format!("cannot open {}: {e}", log_path.display()))?
    };
    let mut command = std::process::Command::new(exe);
    command
        .arg("daemon")
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log);
    // SAFETY: setsid is async-signal-safe, and the closure touches nothing of the parent.
    unsafe {
        std::os::unix::process::CommandExt::pre_exec(&mut command, || {
            rustix::process::setsid().map(|_| ()).map_err(Into::into)
        });
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("cannot start brood daemon: {e}"))?;
    let deadline = tokio::time::Instant::now() + START_WAIT;
    loop {
        if let Some(running) = status(dir).await {
            return Ok((running, true));
        }
        // A start beside another ends at once with the lock; the other answers soon.
        let ended = child.try_wait().ok().flatten();
        if tokio::time::Instant::now() >= deadline {
            let why = match ended {
                Some(status) => format!("it ended with {status}"),
                None => "it does not answer".to_string(),
            };
            return Err(format!(
                "brood daemon did not start: {why}; {} tells more",
                log_path.display()
            ));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directory_is_under_the_runtime_directory_or_in_tmp() {
        assert_eq!(
            dir_of(Some(std::ffi::OsStr::new("/run/user/1000")), 1000),
            PathBuf::from("/run/user/1000/brood")
        );
        assert_eq!(dir_of(None, 1000), PathBuf::from("/tmp/brood-1000"));
        assert_eq!(
            dir_of(Some(std::ffi::OsStr::new("")), 7),
            PathBuf::from("/tmp/brood-7")
        );
        // A relative one counts as unset (SEC-host-paths-as-kernel-resolves §2).
        assert_eq!(
            dir_of(Some("run".as_ref()), 7),
            PathBuf::from("/tmp/brood-7")
        );
    }

    fn base(case: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("brood-daemon-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    fn uid() -> u32 {
        rustix::process::getuid().as_raw()
    }

    #[test]
    fn the_directory_is_made_private_and_another_mode_or_owner_or_a_link_is_refused() {
        //! Verifies: API-daemon-exposes-app-ports G-19
        use std::os::unix::fs::PermissionsExt;
        let base = base("dir");
        let dir = base.join("brood");
        private_dir(&dir, uid()).unwrap();
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o700);
        // Another mode is refused, by name.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let error = private_dir(&dir, uid()).unwrap_err();
        assert!(error.contains("mode 755"), "{error}");
        // Another owner is refused.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let error = private_dir(&dir, uid() + 1).unwrap_err();
        assert!(error.contains("belongs to the user"), "{error}");
        // A link in its place is refused.
        let link = base.join("link");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        let error = private_dir(&link, uid()).unwrap_err();
        assert!(error.contains("no directory"), "{error}");
    }

    #[test]
    fn one_daemon_holds_the_lock() {
        //! Verifies: API-daemon-exposes-app-ports G-19
        let dir = base("lock");
        let first = lock(&dir).unwrap();
        assert!(first.is_some());
        assert!(
            lock(&dir).unwrap().is_none(),
            "a second lock while the first holds"
        );
    }
}
