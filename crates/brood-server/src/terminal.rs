//! The terminal service: the user's login shell on a pseudo-terminal, held as a Session and
//! streamed both ways to the client attached to it (G-17, API-sessions-resume-where-stopped).
//!
//! The shell is started by `std::process` and its pseudo-terminal is served by plain threads, so
//! the service needs no process driver of tokio. Only `serve` brings the signal driver, for its
//! own SIGTERM; the binary without an argument holds no socket (API-server-relay-and-listen-ports
//! §3).

use std::ffi::OsString;
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use brood_proto::v1::terminal_input::Input;
use brood_proto::v1::{TerminalInput, TerminalOpen, TerminalOutput, TerminalSize};

use crate::sessions::{Chunk, Client, Exit, FELL_BEHIND, Kind, Session, Sessions};
use rustix::fs::{Mode, OFlags};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};
use tokio::sync::mpsc;
use tonic::{Status, Streaming};

/// The `$TERM` a shell gets when the client sends none.
const DEFAULT_TERM: &str = "xterm-256color";

/// How long the exit of a shell waits for the output still in the terminal, before it is sent
/// without it: a background job may hold the terminal open long after the shell ended.
const DRAIN: Duration = Duration::from_millis(250);

/// What a login shell runs, given `-c`, to replace itself with the command that follows: `$0` is
/// the program and `$@` its arguments, each passed on as it was given.
pub(crate) const EXEC_COMMAND: &str = "exec \"$0\" \"$@\"";

/// The name a shell runs under to act as a login shell: its file name after a `-`.
pub(crate) fn login_name(shell: &Path) -> OsString {
    let mut argv0 = OsString::from("-");
    argv0.push(shell.file_name().unwrap_or(shell.as_os_str()));
    argv0
}

/// The stream of a terminal's output, as the generated service returns it.
pub type TerminalStream = tokio_stream::wrappers::ReceiverStream<Result<TerminalOutput, Status>>;

/// The account a shell runs for: a line of `/etc/passwd`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Account {
    pub(crate) name: String,
    pub(crate) home: PathBuf,
    pub(crate) shell: PathBuf,
}

impl Account {
    /// The account of `uid` in a passwd file. Without an entry, the account is named by the
    /// number, lives in `/`, and has no shell of its own.
    pub(crate) fn of(passwd: &str, uid: u32) -> Self {
        passwd
            .lines()
            .find_map(|line| {
                let fields: Vec<&str> = line.split(':').collect();
                let [name, _, id, _, _, home, shell] = fields[..] else {
                    return None;
                };
                (id.parse::<u32>().ok()? == uid).then(|| Self {
                    name: name.to_string(),
                    home: PathBuf::from(if home.is_empty() { "/" } else { home }),
                    shell: PathBuf::from(shell),
                })
            })
            .unwrap_or_else(|| Self {
                name: uid.to_string(),
                home: PathBuf::from("/"),
                shell: PathBuf::new(),
            })
    }

    /// The account of this process.
    pub(crate) fn of_this_process() -> Self {
        let uid = std::fs::metadata("/proc/self")
            .map(|m| std::os::unix::fs::MetadataExt::uid(&m))
            .unwrap_or(0);
        let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        Self::of(&passwd, uid)
    }

    /// The shell to run: the account's own where it exists, otherwise `/bin/sh`.
    pub(crate) fn login_shell(&self) -> Option<&Path> {
        [self.shell.as_path(), Path::new("/bin/sh")]
            .into_iter()
            .find(|p| p.is_absolute() && p.is_file())
    }
}

/// Starts a terminal Session from the client's first message, `open`, or attaches to one by
/// `attach`, and returns the stream of its output (API-sessions-resume-where-stopped §1, §3).
pub(crate) async fn open(
    mut input: Streaming<TerminalInput>,
    sessions: Arc<Sessions>,
) -> Result<TerminalStream, Status> {
    let (mut watch, mut reclaim) = (false, false);
    let mut after = 0;
    let identity;
    let (session, size) = match input.message().await? {
        Some(TerminalInput {
            input: Some(Input::Open(open)),
        }) => {
            let mut open = open;
            if !open.cwd.is_empty() {
                if open.command.is_empty() && !enterable(Path::new(&open.cwd)) {
                    // A login shell whose folder is gone or closed to its user starts in the home,
                    // rather than not at all.
                    open.cwd.clear();
                } else {
                    crate::files::checked(&open.cwd)?;
                }
            }
            let account = Account::of_this_process();
            let shell = account.login_shell().ok_or_else(|| {
                Status::failed_precondition(
                    "the container has neither the user's shell nor /bin/sh",
                )
            })?;
            let id = sessions.next_id();
            let pty = Pty::spawn(shell, &account, &open, id)
                .map_err(|e| Status::internal(format!("the terminal did not start: {e}")))?;
            identity = open.client.clone();
            (start(pty, id, open.command.clone(), &sessions)?, None)
        }
        Some(TerminalInput {
            input: Some(Input::Attach(attach)),
        }) => {
            let session = sessions
                .get(attach.session)
                .filter(|session| session.is_terminal())
                .ok_or_else(|| {
                    Status::not_found(format!(
                        "no terminal Session {} in this server",
                        attach.session
                    ))
                })?;
            (watch, reclaim) = (attach.watch, attach.reclaim);
            after = attach.after;
            identity = attach.client;
            (session, attach.size)
        }
        _ => {
            return Err(Status::invalid_argument(
                "a terminal starts with `open` or `attach`",
            ));
        }
    };

    let (output, stream) = mpsc::channel(64);
    let (token, ended) = session.attach(
        Client::Terminal(output.clone()),
        size,
        (watch, reclaim),
        after,
        identity,
    )?;
    tokio::spawn(async move {
        loop {
            tokio::select! {
                message = input.message() => match message {
                    Ok(Some(TerminalInput { input: Some(Input::Data(data)) })) => {
                        session.type_keys(token, data);
                    }
                    Ok(Some(TerminalInput { input: Some(Input::Resize(size)) })) => {
                        session.resize(token, size);
                    }
                    // Everything the client sent before went in by now (§8).
                    Ok(Some(TerminalInput { input: Some(Input::Detach(true)) })) => {
                        session.detach_on_request(token).await;
                        break;
                    }
                    // The call ends with the receipt, which tells the client it arrived.
                    Ok(Some(TerminalInput { input: Some(Input::ExitReceived(true)) })) => {
                        session.exit_received(token, &sessions);
                        break;
                    }
                    Ok(Some(_)) => {}
                    // The client is done typing, or gone: either detaches.
                    Ok(None) | Err(_) => break,
                },
                // Nobody reads the output any more: the client detached.
                // A watcher that fell behind lost its attach; its call ends, and says why
                // (API-sessions-resume-where-stopped §4).
                () = ended.notified() => {
                    // Its queue is full: the status waits behind what it holds.
                    let output = output.clone();
                    tokio::spawn(async move {
                        let _ = output.send(Err(Status::resource_exhausted(FELL_BEHIND))).await;
                    });
                    break;
                }
                () = output.closed() => break,
            }
        }
        // A detach sends the Session no signal (API-sessions-resume-where-stopped §2).
        session.detach(token);
    });
    Ok(tokio_stream::wrappers::ReceiverStream::new(stream))
}

/// Registers a shell that runs on its pseudo-terminal as a Session, with the threads that read
/// its output, write its input, and wait for its end.
fn start(
    pty: Pty,
    id: u64,
    command: Vec<String>,
    sessions: &Arc<Sessions>,
) -> Result<Arc<Session>, Status> {
    let master = pty.master;
    let reader = master.try_clone().map_err(io_status)?;
    let writer = master.try_clone().map_err(io_status)?;
    let (keys, typed) = std::sync::mpsc::channel::<Vec<u8>>();
    // The shell leads its own session and process group, whose id is its pid.
    let group = rustix::process::Pid::from_child(&pty.child);
    let session = sessions.insert(id, Kind::Terminal(master), group, keys, command);
    let (drained, done) = std::sync::mpsc::channel();
    std::thread::spawn({
        let session = Arc::clone(&session);
        move || pump_output(reader, &session, drained)
    });
    std::thread::spawn({
        let session = Arc::clone(&session);
        move || report_exit(pty.child, done, &session)
    });
    std::thread::spawn(move || pump_input(writer, typed));
    Ok(session)
}

fn io_status(error: std::io::Error) -> Status {
    Status::internal(error.to_string())
}

/// A shell on the subordinate side of a pseudo-terminal, and the controlling side.
struct Pty {
    master: File,
    child: Child,
}

impl Pty {
    fn spawn(
        shell: &Path,
        account: &Account,
        open: &TerminalOpen,
        id: u64,
    ) -> std::io::Result<Self> {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)?;
        grantpt(&master)?;
        unlockpt(&master)?;
        tcsetwinsize(&master, winsize(open.size))?;
        let name = PathBuf::from(OsString::from_vec(
            ptsname(&master, Vec::new())?.into_bytes(),
        ));
        // NOCTTY: under runc the server leads a session of its own with no controlling
        // terminal, and the terminal must become the shell's, not the server's.
        let subordinate = rustix::fs::open(
            name,
            OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC,
            Mode::empty(),
        )?;

        let term = if open.term.is_empty() {
            DEFAULT_TERM
        } else {
            &open.term
        };
        let mut command = Command::new(shell);
        if !open.command.is_empty() {
            command.arg("-c").arg(EXEC_COMMAND).args(&open.command);
        }
        let cwd = if !open.cwd.is_empty() {
            Path::new(&open.cwd)
        } else if account.home.is_dir() {
            account.home.as_path()
        } else {
            Path::new("/")
        };
        command
            .arg0(login_name(shell))
            .current_dir(cwd)
            .env("TERM", term)
            .env("HOME", &account.home)
            .env("USER", &account.name)
            .env("LOGNAME", &account.name)
            .env("SHELL", shell)
            .env(crate::SESSION_VARIABLE, id.to_string())
            .stdin(Stdio::from(subordinate.try_clone()?))
            .stdout(Stdio::from(subordinate.try_clone()?))
            .stderr(Stdio::from(subordinate));
        // SAFETY: between fork and exec the closure calls only signal, setsid, and ioctl, which
        // are async-signal-safe, and allocates nothing.
        unsafe {
            command.pre_exec(|| {
                default_signals();
                rustix::process::setsid()?;
                // Standard input is the subordinate side by now.
                let stdin = std::os::fd::BorrowedFd::borrow_raw(0);
                rustix::process::ioctl_tiocsctty(stdin)?;
                Ok(())
            });
        }
        let child = command.spawn()?;
        Ok(Self {
            master: File::from(master),
            child,
        })
    }
}

/// Gives the interrupt and quit signals their default action again in a child about to exec. The
/// server may have inherited them ignored, as a process started in the background does, and a
/// shell cannot trap a signal ignored when it started: Ctrl-C would not reach the command
/// (API-sessions-resume-where-stopped §5).
///
/// # Safety
///
/// Only between fork and exec, where it calls `signal`, which is async-signal-safe.
pub(crate) unsafe fn default_signals() {
    // SAFETY: the caller is between fork and exec; `signal` is async-signal-safe.
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_DFL);
        libc::signal(libc::SIGQUIT, libc::SIG_DFL);
    }
}

pub(crate) fn winsize(size: Option<TerminalSize>) -> Winsize {
    let size = size.unwrap_or(TerminalSize { rows: 24, cols: 80 });
    Winsize {
        ws_row: size.rows.clamp(1, u16::MAX.into()) as u16,
        ws_col: size.cols.clamp(1, u16::MAX.into()) as u16,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

/// Keeps and forwards the terminal's output until the last subordinate descriptor closes, then
/// says so on `drained`.
fn pump_output(mut master: File, session: &Session, drained: std::sync::mpsc::Sender<()>) {
    let mut buffer = vec![0u8; 16 * 1024];
    loop {
        match master.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => session.output(Chunk::Terminal(buffer[..n].to_vec())),
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            // Linux answers EIO once no process holds the subordinate side open.
            Err(_) => break,
        }
    }
    let _ = drained.send(());
}

/// Waits for the shell, gives its last output up to `DRAIN` to arrive, and records how it ended.
fn report_exit(mut child: Child, drained: std::sync::mpsc::Receiver<()>, session: &Arc<Session>) {
    let status = child.wait();
    let _ = drained.recv_timeout(DRAIN);
    let exit = match status {
        Ok(status) => Exit {
            code: status.code().unwrap_or(0),
            signal: status.signal().unwrap_or(0),
        },
        Err(_) => Exit {
            code: -1,
            signal: 0,
        },
    };
    session.exited(exit);
}

/// Writes what the user types into the terminal, on a thread of its own, so a shell that does
/// not read blocks only this thread.
fn pump_input(mut master: File, typed: std::sync::mpsc::Receiver<Vec<u8>>) {
    for data in typed {
        if master.write_all(&data).is_err() {
            break;
        }
    }
}

/// Whether this process's user can enter the folder `path`.
fn enterable(path: &Path) -> bool {
    path.is_dir() && rustix::fs::access(path, rustix::fs::Access::EXEC_OK).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\n\
                          vscode:x:1000:1000::/home/vscode:/usr/bin/zsh\n\
                          nobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin\n";

    #[test]
    fn account_reads_name_home_and_shell_of_the_uid() {
        assert_eq!(
            Account::of(PASSWD, 1000),
            Account {
                name: "vscode".into(),
                home: "/home/vscode".into(),
                shell: "/usr/bin/zsh".into(),
            }
        );
    }

    #[test]
    fn account_of_root_and_of_another_uid() {
        assert_eq!(Account::of(PASSWD, 0).name, "root");
        assert_eq!(
            Account::of(PASSWD, 65534).home,
            PathBuf::from("/nonexistent")
        );
    }

    #[test]
    fn account_without_an_entry_is_named_by_the_number() {
        let account = Account::of(PASSWD, 4242);
        assert_eq!(account.name, "4242");
        assert_eq!(account.home, PathBuf::from("/"));
        assert_eq!(account.shell, PathBuf::new());
    }

    #[test]
    fn a_missing_shell_falls_back_to_bin_sh() {
        let account = Account {
            name: "x".into(),
            home: "/".into(),
            shell: "/no/such/shell".into(),
        };
        assert_eq!(account.login_shell(), Some(Path::new("/bin/sh")));
    }

    #[test]
    fn winsize_defaults_and_clamps() {
        let default = winsize(None);
        assert_eq!((default.ws_row, default.ws_col), (24, 80));
        let clamped = winsize(Some(TerminalSize {
            rows: 0,
            cols: 1 << 20,
        }));
        assert_eq!((clamped.ws_row, clamped.ws_col), (1, u16::MAX));
    }
}
