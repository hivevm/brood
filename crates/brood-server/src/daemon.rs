//! The Brood Server as a process of its own that outlives every Exec Tunnel, its Unix socket, and
//! the relay that joins a tunnel to it (API-server-relay-and-listen-ports §1, §2, §4).

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustix::fs::{FlockOperation, flock};

use crate::{BroodService, serve_shared};

/// The directory under which each user's Brood Server keeps its socket, one directory per UID
/// (API-server-relay-and-listen-ports §2). `brood-core` places it with the mode `1777`, as `/tmp`
/// has it, so that each user creates its own directory in it.
pub const RUN_DIR: &str = "/run/brood";

/// The name of the socket in a user's directory.
pub const SOCKET: &str = "server.sock";
/// The lock the one Brood Server of a user holds while it runs.
const LOCK: &str = "server.lock";
/// The process id of the Brood Server that holds the lock.
const PID: &str = "server.pid";

/// How long a relay waits for a Brood Server that is still starting.
const CONNECT_WAIT: Duration = Duration::from_secs(5);
/// How long `stop` waits for a Brood Server to end before it kills it.
const STOP_WAIT: Duration = Duration::from_secs(5);

/// The directory of the user `uid` under `base`, created with the mode `0700` where it is
/// missing. Refuses one that is no directory, belongs to another user, or has another mode, since
/// another user could have made it to reach the socket.
pub fn socket_dir(base: &Path, uid: u32) -> Result<PathBuf, String> {
    let dir = base.join(uid.to_string());
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(format!("cannot create {}: {e}", dir.display())),
    }
    let meta = std::fs::symlink_metadata(&dir)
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
    Ok(dir)
}

/// The lock of the Brood Server in `dir`, or `None` where another process holds it. The lock
/// lasts as long as the file stays open.
pub fn lock(dir: &Path) -> io::Result<Option<File>> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dir.join(LOCK))?;
    match flock(&file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(Some(file)),
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Runs the Brood Server of `dir`: takes its lock, listens on its socket, and serves each
/// connection until the process ends. Returns at once where another Brood Server holds the lock.
pub async fn run(dir: &Path, service: BroodService) -> Result<(), String> {
    let Some(_lock) = lock(dir).map_err(|e| format!("cannot lock {}: {e}", dir.display()))? else {
        return Ok(());
    };
    std::fs::write(dir.join(PID), std::process::id().to_string())
        .map_err(|e| format!("cannot write the process id: {e}"))?;
    let socket = dir.join(SOCKET);
    // A server that was killed leaves its socket behind; the lock says no one serves it.
    match std::fs::remove_file(&socket) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("cannot remove {}: {e}", socket.display())),
    }
    let listener = tokio::net::UnixListener::bind(&socket)
        .map_err(|e| format!("cannot listen on {}: {e}", socket.display()))?;
    // SIGTERM, from `stop`, ends the Sessions with the server
    // (API-server-relay-and-listen-ports §9).
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|e| format!("cannot catch SIGTERM: {e}"))?;
    let sessions = service.sessions();
    let service = Arc::new(service);
    // `stop` asks on the socket too, where an engine keeps its execs from signalling each other,
    // as Kiri does.
    let (stop, mut stopped) = tokio::sync::mpsc::channel::<()>(1);
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    let (service, stop) = (Arc::clone(&service), stop.clone());
                    tokio::spawn(async move {
                        if let Err(error) = connection(stream, service, stop).await {
                            eprintln!("brood-server: a connection failed: {error}");
                        }
                    });
                }
                Err(error) => eprintln!("brood-server: accept failed: {error}"),
            },
            _ = terminate.recv() => break,
            Some(()) = stopped.recv() => break,
        }
    }
    let _ = tokio::task::spawn_blocking(move || sessions.end_all()).await;
    let _ = std::fs::remove_file(&socket);
    Ok(())
}

/// The first byte of a connection that asks the server to end with its Sessions. A relay's
/// connection starts with the HTTP/2 preface, `PRI`, never with it.
pub const STOP: u8 = 0;

/// Serves one connection on the socket, or ends the server where its first byte is `STOP`.
async fn connection(
    stream: tokio::net::UnixStream,
    service: Arc<BroodService>,
    stop: tokio::sync::mpsc::Sender<()>,
) -> Result<(), String> {
    use tokio::io::AsyncReadExt;
    let (mut read, write) = stream.into_split();
    let mut first = [0u8; 1];
    if read.read(&mut first).await.map_err(|e| e.to_string())? == 0 {
        return Ok(());
    }
    if first[0] == STOP {
        let _ = stop.send(()).await;
        return Ok(());
    }
    let read = AsyncReadExt::chain(std::io::Cursor::new(first), read);
    serve_shared(tokio::io::join(read, write), service)
        .await
        .map_err(|e| e.to_string())
}

/// The byte a relay writes first when a Brood Server answered; any other says none did.
pub const RELAY_CONNECTED: u8 = 1;
/// The byte a relay writes first when no Brood Server answered.
pub const RELAY_NONE: u8 = 0;

/// Joins standard input and output to one connection on the socket of `dir`, and returns when
/// either side closes. Carries bytes only, after one byte of its own: `RELAY_CONNECTED`, or
/// `RELAY_NONE` where no server answers, so that `brood-core` starts one only then
/// (API-server-relay-and-listen-ports §1, §4). With `wait`, it waits for a server that is still
/// starting.
pub fn relay(dir: &Path, wait: bool) -> Result<(), String> {
    // Standard output unbuffered: `Stdout` buffers by lines, which would hold back frames of
    // HTTP/2.
    let mut output = std::fs::File::from(
        std::os::fd::AsFd::as_fd(&io::stdout())
            .try_clone_to_owned()
            .map_err(|e| format!("no standard output: {e}"))?,
    );
    let socket = dir.join(SOCKET);
    let stream = match connect(&socket, if wait { CONNECT_WAIT } else { Duration::ZERO }) {
        Ok(stream) => stream,
        Err(error) => {
            let _ = output.write_all(&[RELAY_NONE]);
            return if wait {
                Err(format!(
                    "{error}; the server writes why it ended to its standard error, which a \
                     detached exec discards: run '{} serve' in the container to see it",
                    std::env::args()
                        .next()
                        .unwrap_or_else(|| "brood-server".into())
                ))
            } else {
                Ok(())
            };
        }
    };
    output
        .write_all(&[RELAY_CONNECTED])
        .map_err(|e| format!("the relay failed: {e}"))?;
    let mut to_server = stream
        .try_clone()
        .map_err(|e| format!("cannot share the connection: {e}"))?;
    let mut from_server = stream;
    // Standard input to the server. Its end closes the server's side for writing, so that the
    // server ends the connection, and the copy below ends.
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        let _ = pump(&mut input, &mut to_server);
        let _ = to_server.shutdown(std::net::Shutdown::Write);
    });
    pump(&mut from_server, &mut output).map_err(|e| format!("the relay failed: {e}"))
}

/// Connects to `socket`, trying again for up to `wait` while no server listens there yet.
fn connect(socket: &Path, wait: Duration) -> Result<UnixStream, String> {
    let started = Instant::now();
    loop {
        match UnixStream::connect(socket) {
            Ok(stream) => return Ok(stream),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) && started.elapsed() < wait =>
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                return Err(format!(
                    "no Brood Server answers on {}: {e}",
                    socket.display()
                ));
            }
        }
    }
}

/// Copies `from` to `to` until `from` ends, flushing each chunk.
fn pump(from: &mut impl Read, to: &mut impl Write) -> io::Result<()> {
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = match from.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        to.write_all(&buffer[..read])?;
        to.flush()?;
    }
}

/// Ends the Brood Server of `dir`: `SIGTERM` to the process that holds the lock, then `SIGKILL`
/// where it still holds it after a while. Returns whether a server ran
/// (API-server-relay-and-listen-ports §9).
pub fn stop(dir: &Path) -> Result<bool, String> {
    if let Some(_free) = lock(dir).map_err(|e| format!("cannot lock {}: {e}", dir.display()))? {
        return Ok(false);
    }
    let pid = std::fs::read_to_string(dir.join(PID))
        .map_err(|e| format!("cannot read the process id: {e}"))?;
    let pid = pid
        .trim()
        .parse::<i32>()
        .ok()
        .and_then(rustix::process::Pid::from_raw)
        .ok_or_else(|| format!("no process id in {}", dir.join(PID).display()))?;
    // The file may name a server that has ended and whose id another process took since: a new
    // server takes the lock before it writes its own id. Only a process that is a Brood Server
    // gets a signal, and only its children a hang-up.
    let server = is_server(pid.as_raw_nonzero().get());
    // The server's children lead process groups of their own: its Sessions, and the commands
    // bound to a call. They are named now, since they lose their parent with the server.
    let groups: Vec<rustix::process::Pid> = if server {
        children(pid.as_raw_nonzero().get())
            .into_iter()
            .filter_map(rustix::process::Pid::from_raw)
            .collect()
    } else {
        Vec::new()
    };
    let hang_up = || {
        for group in &groups {
            let _ = rustix::process::kill_process_group(*group, rustix::process::Signal::HUP);
        }
    };
    // The server ends its Sessions on `STOP` from its socket, or on SIGTERM, and lets go of the
    // lock. The socket serves where the engine keeps execs from signalling each other; a server
    // of an older release knows only SIGTERM, ends at once, and leaves its children, and none
    // ends a command bound to a call: what of them is left is hung up after it. A group whose
    // leader the server reaped may hold background jobs still, which the hang-up reaches; its id
    // may also have gone to another group meanwhile, a small risk a restart takes.
    let asked = UnixStream::connect(dir.join(SOCKET))
        .and_then(|mut stream| stream.write_all(&[STOP]))
        .is_ok();
    let ended = |wait: Duration| -> Result<bool, String> {
        let started = Instant::now();
        while started.elapsed() < wait {
            if lock(dir).map_err(|e| e.to_string())?.is_some() {
                return Ok(true);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(false)
    };
    if asked && ended(STOP_WAIT)? {
        hang_up();
        return Ok(true);
    }
    if !server {
        return Err(format!(
            "the process {} that {} names is no Brood Server; try again",
            pid.as_raw_nonzero(),
            dir.join(PID).display()
        ));
    }
    rustix::process::kill_process(pid, rustix::process::Signal::TERM).map_err(|e| {
        format!(
            "the Brood Server {} did not end when asked on its socket, and SIGTERM cannot reach \
             it: {e}",
            pid.as_raw_nonzero()
        )
    })?;
    if ended(STOP_WAIT)? {
        hang_up();
        return Ok(true);
    }
    // A server that does not end is hung up with its children, and killed.
    hang_up();
    rustix::process::kill_process(pid, rustix::process::Signal::KILL).map_err(|e| {
        format!(
            "cannot send SIGKILL to the Brood Server {}: {e}",
            pid.as_raw_nonzero()
        )
    })?;
    std::thread::sleep(Duration::from_millis(500));
    match lock(dir).map_err(|e| e.to_string())? {
        Some(_) => Ok(true),
        None => {
            let state = std::fs::read_to_string(format!("/proc/{}/status", pid.as_raw_nonzero()))
                .ok()
                .and_then(|status| {
                    status
                        .lines()
                        .find(|l| l.starts_with("State:"))
                        .map(str::to_string)
                })
                .unwrap_or_else(|| "no process".into());
            Err(format!(
                "the Brood Server {} does not end and holds its lock ({state})",
                pid.as_raw_nonzero()
            ))
        }
    }
}

/// The processes whose parent is `pid`, by `/proc/<pid>/stat`.
fn children(pid: i32) -> Vec<i32> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<i32>().ok())
        .filter(|child| {
            parent_of(&std::fs::read_to_string(format!("/proc/{child}/stat")).unwrap_or_default())
                == Some(pid)
        })
        .collect()
}

/// The parent's process id in a line of `/proc/<pid>/stat`, after the command in parentheses.
fn parent_of(stat: &str) -> Option<i32> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// Whether the process `pid` runs `brood-server serve`, by its command line.
fn is_server(pid: i32) -> bool {
    let Ok(cmdline) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
        return false;
    };
    let mut args = cmdline.split(|b| *b == 0);
    let program = args.next().unwrap_or_default();
    program.ends_with(b"brood-server") && args.next() == Some(b"serve".as_slice())
}

/// The folder the Brood Servers are placed in, one folder per version and digest
/// (SEC-servers-placed-and-pruned §2).
pub const PLACED_DIR: &str = "/opt/brood";

/// Whether `name` is the name of a placed folder: a version, a dash, and 16 hexadecimal digits.
fn is_placed_folder(name: &str) -> bool {
    name.rsplit_once('-').is_some_and(|(version, digest)| {
        !version.is_empty() && digest.len() == 16 && digest.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// The folders under `root` that a process of `proc_dir` runs from: the folder of its program, as
/// its first argument or its executable names it.
fn folders_in_use(root: &Path, proc_dir: &Path) -> std::collections::BTreeSet<PathBuf> {
    let mut used = std::collections::BTreeSet::new();
    let Ok(entries) = std::fs::read_dir(proc_dir) else {
        return used;
    };
    for entry in entries.flatten() {
        if !entry
            .file_name()
            .to_string_lossy()
            .bytes()
            .all(|b| b.is_ascii_digit())
        {
            continue;
        }
        let mut programs = Vec::new();
        if let Ok(cmdline) = std::fs::read(entry.path().join("cmdline"))
            && let Some(first) = cmdline.split(|b| *b == 0).next()
        {
            programs.push(PathBuf::from(String::from_utf8_lossy(first).into_owned()));
        }
        if let Ok(exe) = std::fs::read_link(entry.path().join("exe")) {
            programs.push(exe);
        }
        for program in programs {
            if let Some(folder) = program.parent()
                && folder.parent() == Some(root)
            {
                used.insert(folder.to_path_buf());
            }
        }
    }
    used
}

/// How long a placed folder stays after its binary arrived, whether a process runs from it or
/// not: another client may have placed it and not yet started its relay.
pub const PRUNE_GRACE: Duration = Duration::from_secs(600);

/// Whether the folder `path` or its binary changed within `grace`. The change time counts: an
/// upload sets it, and no archive can set it back.
fn changed_within(path: &Path, grace: Duration) -> bool {
    use std::os::unix::fs::MetadataExt;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    [path.to_path_buf(), path.join("brood-server")]
        .iter()
        .filter_map(|p| std::fs::symlink_metadata(p).ok())
        .any(|meta| {
            now.saturating_sub(meta.ctime()) < i64::try_from(grace.as_secs()).unwrap_or(i64::MAX)
        })
}

/// Removes each placed folder under `root` that no process of `proc_dir` runs from and that
/// changed no sooner than `grace` ago, `own` excepted, and returns those it removed (G-20). A
/// folder of another name stays.
pub fn prune(
    root: &Path,
    proc_dir: &Path,
    own: &Path,
    grace: Duration,
) -> Result<Vec<PathBuf>, String> {
    let used = folders_in_use(root, proc_dir);
    let entries =
        std::fs::read_dir(root).map_err(|e| format!("cannot read {}: {e}", root.display()))?;
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let placed = is_placed_folder(&entry.file_name().to_string_lossy());
        let folder = entry.file_type().is_ok_and(|t| t.is_dir());
        if !placed || !folder || path == own || used.contains(&path) || changed_within(&path, grace)
        {
            continue;
        }
        std::fs::remove_dir_all(&path)
            .map_err(|e| format!("cannot remove {}: {e}", path.display()))?;
        removed.push(path);
    }
    removed.sort();
    Ok(removed)
}

#[cfg(test)]
mod tests {
    //! Verifies: API-server-relay-and-listen-ports
    use super::*;

    fn base(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("brood-server-daemon-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn uid() -> u32 {
        rustix::process::getuid().as_raw()
    }

    #[test]
    fn the_directory_of_a_user_is_made_with_the_mode_700() {
        let base = base("made");
        let dir = socket_dir(&base, uid()).expect("a directory");
        let meta = std::fs::metadata(&dir).unwrap();
        assert_eq!(meta.mode() & 0o7777, 0o700);
        assert_eq!(dir, base.join(uid().to_string()));
        // A second start finds it as it is.
        assert_eq!(socket_dir(&base, uid()).expect("again"), dir);
    }

    #[test]
    fn a_directory_of_another_mode_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let base = base("mode");
        let dir = base.join(uid().to_string());
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let error = socket_dir(&base, uid()).unwrap_err();
        assert!(error.contains("755"), "{error}");
    }

    #[test]
    fn a_directory_of_another_user_is_refused() {
        let base = base("owner");
        let error = socket_dir(&base, uid() + 1).unwrap_err();
        assert!(error.contains("belongs to the user"), "{error}");
    }

    #[test]
    fn a_symbolic_link_in_place_of_the_directory_is_refused() {
        let base = base("link");
        let target = base.join("elsewhere");
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&target)
            .unwrap();
        std::os::unix::fs::symlink(&target, base.join(uid().to_string())).unwrap();
        let error = socket_dir(&base, uid()).unwrap_err();
        assert!(error.contains("no directory"), "{error}");
    }

    #[test]
    fn one_lock_at_a_time() {
        let dir = socket_dir(&base("lock"), uid()).unwrap();
        let first = lock(&dir).unwrap();
        assert!(first.is_some());
        assert!(
            lock(&dir).unwrap().is_none(),
            "a second lock while the first holds"
        );
        drop(first);
        // A child that another test forks holds a copy of the file until it executes its
        // program, and the lock with it: the lock comes free within moments.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while lock(&dir).unwrap().is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "the lock after the first let go"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn only_a_process_of_brood_server_serve_is_a_server() {
        assert!(!is_server(std::process::id() as i32), "the test binary");
        assert!(!is_server(i32::MAX), "no process");
    }

    #[test]
    fn the_parent_follows_the_command_even_with_parentheses_in_it() {
        assert_eq!(parent_of("42 (sh) S 7 42 42 0"), Some(7));
        assert_eq!(parent_of("43 (a) b) R 9 43"), Some(9));
        assert_eq!(parent_of(""), None);
    }

    #[test]
    fn the_children_of_this_process_are_found() {
        let mut child = std::process::Command::new("sleep")
            .arg("5")
            .spawn()
            .unwrap();
        let found = children(std::process::id() as i32);
        let _ = child.kill();
        let _ = child.wait();
        assert!(found.contains(&(child.id() as i32)), "{found:?}");
    }

    #[test]
    fn stop_without_a_server_says_none_ran() {
        let dir = socket_dir(&base("stop"), uid()).unwrap();
        assert_eq!(stop(&dir), Ok(false));
    }

    #[test]
    fn prune_removes_the_placed_folders_no_process_runs_from() {
        // Verifies: SEC-servers-placed-and-pruned
        let base = base("prune");
        let root = base.join("opt-brood");
        let folder = |name: &str| {
            let path = root.join(name);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("brood-server"), b"").unwrap();
            path
        };
        let own = folder("0.2.0-cccccccccccccccc");
        let running = folder("0.1.0-aaaaaaaaaaaaaaaa");
        let old = folder("0.0.9-bbbbbbbbbbbbbbbb");
        let other = folder("notes");
        // A process runs the older server; another runs something else.
        let proc_dir = base.join("proc");
        for (pid, program) in [
            ("17", running.join("brood-server")),
            ("23", PathBuf::from("/usr/bin/sleep")),
        ] {
            std::fs::create_dir_all(proc_dir.join(pid)).unwrap();
            let mut cmdline = program.display().to_string().into_bytes();
            cmdline.extend_from_slice(b"\0serve\0");
            std::fs::write(proc_dir.join(pid).join("cmdline"), cmdline).unwrap();
        }
        std::fs::create_dir_all(proc_dir.join("self")).unwrap();

        // Within the grace, a folder that arrived just now stays.
        assert!(
            prune(&root, &proc_dir, &own, PRUNE_GRACE)
                .unwrap()
                .is_empty()
        );
        let removed = prune(&root, &proc_dir, &own, Duration::ZERO).unwrap();
        assert_eq!(removed, std::slice::from_ref(&old));
        assert!(own.exists() && running.exists() && other.exists());
        assert!(!old.exists());
        let error = prune(&base.join("missing"), &proc_dir, &own, Duration::ZERO).unwrap_err();
        assert!(error.contains("cannot read"), "{error}");
    }
}
