//! The terminal service: the user's login shell on a pseudo-terminal, streamed both ways (G-6).
//!
//! The shell is started by `std::process` and its pseudo-terminal is served by plain threads, so
//! the server needs neither tokio's process driver nor its signal driver, which opens a socket
//! (API-server-outlives-its-tunnel §3; CONVENTIONS.md, "A test of a binary keeps its features").

use std::ffi::OsString;
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use brood_proto::v1::terminal_input::Input;
use brood_proto::v1::terminal_output::Output;
use brood_proto::v1::{TerminalExit, TerminalInput, TerminalOpen, TerminalOutput, TerminalSize};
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

/// Opens a terminal from the client's first message and returns the stream of its output.
pub(crate) async fn open(mut input: Streaming<TerminalInput>) -> Result<TerminalStream, Status> {
    let open = match input.message().await? {
        Some(TerminalInput {
            input: Some(Input::Open(open)),
        }) => open,
        _ => return Err(Status::invalid_argument("a terminal starts with `open`")),
    };
    if !open.cwd.is_empty() {
        crate::files::checked(&open.cwd)?;
    }
    let account = Account::of_this_process();
    let shell = account.login_shell().ok_or_else(|| {
        Status::failed_precondition("the container has neither the user's shell nor /bin/sh")
    })?;
    let pty = Pty::spawn(shell, &account, &open)
        .map_err(|e| Status::internal(format!("the terminal did not start: {e}")))?;

    let (output, stream) = mpsc::channel(64);
    let session = rustix::process::Pid::from_child(&pty.child);
    let master = Arc::new(pty.master);
    let (drained, done) = std::sync::mpsc::channel();
    let reader = master.try_clone().map_err(io_status)?;
    let sender = output.clone();
    std::thread::spawn(move || pump_output(reader, sender, drained));
    let sender = output.clone();
    std::thread::spawn(move || report_exit(pty.child, done, sender));

    let (keys, typed) = std::sync::mpsc::channel::<Vec<u8>>();
    let writer = master.try_clone().map_err(io_status)?;
    std::thread::spawn(move || pump_input(writer, typed));
    tokio::spawn(async move {
        let mut keys = Some(keys);
        loop {
            tokio::select! {
                message = input.message(), if keys.is_some() => match message {
                    Ok(Some(TerminalInput { input: Some(Input::Data(data)) })) => {
                        if keys.as_ref().is_some_and(|k| k.send(data).is_err()) {
                            keys = None;
                        }
                    }
                    Ok(Some(TerminalInput { input: Some(Input::Resize(size)) })) => {
                        let _ = tcsetwinsize(master.as_fd(), winsize(Some(size)));
                    }
                    Ok(Some(_)) => {}
                    // The client is done typing; the shell runs on until it ends.
                    Ok(None) => keys = None,
                    // The client reset the call: hang up, as a closed terminal window does.
                    Err(_) => break,
                },
                // Nobody reads the output any more: hang up.
                () = output.closed() => break,
            }
        }
        // The shell leads its own session and process group, whose id is its pid.
        let _ = rustix::process::kill_process_group(session, rustix::process::Signal::HUP);
    });
    Ok(tokio_stream::wrappers::ReceiverStream::new(stream))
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
    fn spawn(shell: &Path, account: &Account, open: &TerminalOpen) -> std::io::Result<Self> {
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
            .stdin(Stdio::from(subordinate.try_clone()?))
            .stdout(Stdio::from(subordinate.try_clone()?))
            .stderr(Stdio::from(subordinate));
        // SAFETY: between fork and exec the closure calls only setsid and ioctl, which are
        // async-signal-safe, and allocates nothing.
        unsafe {
            command.pre_exec(|| {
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

fn winsize(size: Option<TerminalSize>) -> Winsize {
    let size = size.unwrap_or(TerminalSize { rows: 24, cols: 80 });
    Winsize {
        ws_row: size.rows.clamp(1, u16::MAX.into()) as u16,
        ws_col: size.cols.clamp(1, u16::MAX.into()) as u16,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

/// Forwards the terminal's output until the last subordinate descriptor closes or nobody reads
/// it, then says so on `drained`.
fn pump_output(
    mut master: File,
    output: mpsc::Sender<Result<TerminalOutput, Status>>,
    drained: std::sync::mpsc::Sender<()>,
) {
    let mut buffer = vec![0u8; 16 * 1024];
    loop {
        match master.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                let data = Output::Data(buffer[..n].to_vec());
                if output.blocking_send(Ok(message(data))).is_err() {
                    break;
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            // Linux answers EIO once no process holds the subordinate side open.
            Err(_) => break,
        }
    }
    let _ = drained.send(());
}

/// Waits for the shell, gives its last output up to `DRAIN` to arrive, and sends how it ended.
fn report_exit(
    mut child: Child,
    drained: std::sync::mpsc::Receiver<()>,
    output: mpsc::Sender<Result<TerminalOutput, Status>>,
) {
    let status = child.wait();
    let _ = drained.recv_timeout(DRAIN);
    let exit = match status {
        Ok(status) => TerminalExit {
            code: status.code().unwrap_or(0),
            signal: status.signal().unwrap_or(0),
        },
        Err(e) => {
            let _ = output.blocking_send(Err(io_status(e)));
            return;
        }
    };
    let _ = output.blocking_send(Ok(message(Output::Exit(exit))));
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

fn message(output: Output) -> TerminalOutput {
    TerminalOutput {
        output: Some(output),
    }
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
