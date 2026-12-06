//! Driving a Session from brood's own streams: a command's from standard input, output, and
//! error, a terminal's from the local terminal. Both loops take their streams and the signals
//! brood receives as parameters, so that a test drives them over an in-process server
//! (API-sessions-with-watchers §9).

use std::time::Duration;

use brood_client::{Connection, Event, Process, ProcessEvent, SessionInfo, Size, Terminal};
use brood_core::{DockerBackend, open_tunnel, server_dir, workspace};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;

/// The result of a command, as `main` reads it.
pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The status brood ends with when it left a Session without its exit, for a lost tunnel, a
/// closed local terminal, or a takeover: never 0, so that a script does not take it for success.
pub(crate) const LEFT: i32 = 1;

/// Signal numbers as brood receives them.
pub(crate) const SIGHUP: i32 = 1;
pub(crate) const SIGINT: i32 = 2;
pub(crate) const SIGQUIT: i32 = 3;
pub(crate) const SIGPIPE: i32 = 13;
pub(crate) const SIGTERM: i32 = 15;

/// Why brood left a Session it did not see end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Left {
    /// The detach keys of a terminal: the user left on purpose.
    Keys,
    /// A signal to brood.
    Signal(i32),
    /// The tunnel ended.
    Lost,
    /// The local terminal took no more output.
    Closed,
    /// Another client attached to the Session.
    TakenOver,
}

impl Left {
    /// The status brood ends with: 0 for the detach keys, 128 and the signal's number for a
    /// signal, as a shell reports it, and `LEFT` otherwise.
    pub(crate) fn status(self) -> i32 {
        match self {
            Self::Keys => 0,
            Self::Signal(number) => 128 + number,
            Self::Lost | Self::Closed | Self::TakenOver => LEFT,
        }
    }

    /// What brood says before it names the Session to attach to again, where anything.
    fn cause(self) -> Option<String> {
        match self {
            Self::Lost => Some("the connection to the Brood Server ended".into()),
            Self::Closed => Some("the local terminal closed".into()),
            Self::Keys | Self::Signal(_) | Self::TakenOver => None,
        }
    }

    /// Whether the Session hears of the detach: not where it went, or another client holds it.
    fn detaches(self) -> bool {
        !matches!(self, Self::Lost | Self::TakenOver)
    }
}

/// Says to `notes` why brood left the Session `id`, and how to attach to it again. Where
/// `fresh` asks for it, the first line starts on a line of its own, below the terminal's last.
fn report(left: Left, id: u64, fresh: bool, notes: &mut impl std::io::Write) {
    let start = if fresh { "\n" } else { "" };
    let _ = if left == Left::TakenOver {
        writeln!(
            notes,
            "{start}another client took Session {id} over; it runs on there, and \
             `brood attach {id}` attaches to it again"
        )
    } else {
        let cause = left
            .cause()
            .map(|c| format!("{start}{c}\n"))
            .unwrap_or_default();
        let start = if cause.is_empty() { start } else { "" };
        writeln!(
            notes,
            "{cause}{start}detached from Session {id}; `brood attach {id}` attaches to it again"
        )
    };
}

/// The container `given` names, or the current Workspace's, and a connection to its Brood
/// Server.
pub(crate) async fn connect(given: Option<&str>) -> Result<(String, Connection)> {
    let backend = DockerBackend::connect()?;
    let container = workspace::resolve(&backend, given, &workspace::current_file()?).await?;
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let connection = Connection::connect(tunnel).await?;
    Ok((container, connection))
}

/// The number of a signal given by name, with or without `SIG`, or by number, as the Linux of a
/// Workspace numbers it.
pub(crate) fn signal_number(name: &str) -> std::result::Result<i32, String> {
    brood_client::signal_number(name)
}

/// The command of a Session as a listing shows it.
pub(crate) fn command(info: &SessionInfo) -> String {
    if info.command.is_empty() {
        "(login shell)".to_string()
    } else {
        info.command.join(" ")
    }
}

/// The signals brood leaves a Session on, or passes to it, by their numbers.
pub(crate) fn signals(numbers: &[i32]) -> Result<mpsc::Receiver<i32>> {
    use tokio::signal::unix::{SignalKind, signal};
    let (sender, receiver) = mpsc::channel(4);
    for &number in numbers {
        let mut caught = signal(SignalKind::from_raw(number))?;
        let sender = sender.clone();
        tokio::spawn(async move {
            while caught.recv().await.is_some() {
                if sender.send(number).await.is_err() {
                    return;
                }
            }
        });
    }
    Ok(receiver)
}

/// Where the output of a process Session goes: its standard output and error, and brood's own
/// lines.
pub(crate) struct Outputs<O, E, N> {
    pub(crate) output: O,
    pub(crate) errors: E,
    pub(crate) notes: N,
}

/// The local side of a terminal Session: what is typed, where the terminal's output goes, a guard
/// of the local terminal's mode, and brood's own lines.
pub(crate) struct Local<I, O, G, N> {
    /// Whether the client watches: what is typed goes nowhere but to the detach keys.
    pub(crate) watch: bool,
    pub(crate) input: I,
    /// The keys that detach.
    pub(crate) keys: DetachKeys,
    pub(crate) output: O,
    pub(crate) guard: G,
    pub(crate) notes: N,
}

/// Joins a process Session to brood's streams until it ends, another client takes it over, or
/// brood leaves it. `SIGINT` goes to the command; another signal and a lost tunnel leave. `input`
/// goes to the command where given, and its end closes the command's input where `close` asks
/// for it: an attach leaves the input open, for the next client.
pub(crate) async fn drive_process<I, O, E, N>(
    mut process: Process,
    watch: bool,
    input: Option<I>,
    close: bool,
    outputs: Outputs<O, E, N>,
    mut signals: mpsc::Receiver<i32>,
) -> Result<i32>
where
    I: AsyncRead + Unpin + Send + 'static,
    O: AsyncWrite + Unpin,
    E: AsyncWrite + Unpin,
    N: std::io::Write,
{
    let Outputs {
        mut output,
        mut errors,
        mut notes,
    } = outputs;
    let id = process.id().unwrap_or_default();
    let control = process.control();
    tokio::spawn(async move {
        let mut buffer = vec![0u8; 16 * 1024];
        if let Some(mut input) = input {
            loop {
                match input.read(&mut buffer).await {
                    Ok(n) if n > 0 => {
                        if control.write(&buffer[..n]).await.is_err() {
                            return;
                        }
                    }
                    _ => break,
                }
            }
        }
        if close {
            let _ = control.close_stdin().await;
        }
    });
    let left = loop {
        tokio::select! {
            event = process.next() => match event {
                Ok(Some(ProcessEvent::Stdout(data))) => {
                    let written = match output.write_all(&data).await {
                        Ok(()) => output.flush().await,
                        Err(e) => Err(e),
                    };
                    if let Err(e) = written {
                        if e.kind() == std::io::ErrorKind::BrokenPipe {
                            // A watcher signals nothing; it leaves (API-sessions-with-watchers §3).
                            if watch {
                                break Left::Closed;
                            }
                            return Ok(reader_gone(&mut process).await);
                        }
                        return Err(e.into());
                    }
                }
                Ok(Some(ProcessEvent::Stderr(data))) => {
                    errors.write_all(&data).await?;
                    errors.flush().await?;
                }
                Ok(Some(ProcessEvent::Exit(status))) => return Ok(status.as_shell_status()),
                Ok(Some(ProcessEvent::TakenOver)) => break Left::TakenOver,
                // A lost tunnel leaves too; the command runs on in the container.
                Ok(None) | Err(_) => break Left::Lost,
            },
            Some(number) = signals.recv() => {
                // A watcher's Ctrl-C leaves, since it signals nothing (API-sessions-with-watchers §3).
                if number == SIGINT && !watch {
                    let _ = process.control().signal(SIGINT).await;
                } else {
                    break Left::Signal(number);
                }
            }
        }
    };
    if left.detaches() {
        process.detach().await;
    }
    report(left, id, false, &mut notes);
    Ok(left.status())
}

/// A reader of the command's output that went away, as `head` does: the command gets SIGPIPE,
/// and SIGHUP two seconds later where it ignores it, as Python does, and brood ends as a shell's
/// pipeline does. A Session gets no SIGHUP from a dropped call.
async fn reader_gone(process: &mut Process) -> i32 {
    for signal in [SIGPIPE, SIGHUP] {
        let _ = process.control().signal(signal).await;
        let ended = tokio::time::timeout(Duration::from_secs(2), async {
            while let Ok(Some(event)) = process.next().await {
                if matches!(event, ProcessEvent::Exit(_)) {
                    return;
                }
            }
        })
        .await;
        if ended.is_ok() {
            break;
        }
    }
    128 + SIGPIPE
}

/// Joins a terminal Session to the local terminal until the shell ends, another client takes it
/// over, or brood leaves it: on the detach keys, a signal, a lost tunnel, or a closed local
/// terminal. The end of `input` leaves the Session attached until it ends. `guard` drops before
/// brood writes its own lines to `notes`, so that a guard of the local terminal's raw mode gives
/// the lines their line ends back.
pub(crate) async fn drive_terminal<I, O, G, N>(
    mut terminal: Terminal,
    local: Local<I, O, G, N>,
    mut signals: mpsc::Receiver<i32>,
    mut resizes: mpsc::Receiver<Size>,
) -> Result<i32>
where
    I: AsyncRead + Unpin + Send + 'static,
    O: AsyncWrite + Unpin,
    N: std::io::Write,
{
    let Local {
        watch,
        mut input,
        keys: detach_keys,
        mut output,
        guard,
        mut notes,
    } = local;
    let id = terminal.id();
    // A channel, not a oneshot: the loop below polls it again after its sender is gone.
    let (detach, mut detached) = mpsc::channel::<()>(1);
    let keys = terminal.keys();
    tokio::spawn(async move {
        let mut buffer = vec![0u8; 4096];
        let mut filter = detach_keys;
        while let Ok(n) = input.read(&mut buffer).await {
            if n == 0 {
                break;
            }
            let (typed, leave) = filter.feed(&buffer[..n]);
            if !watch && !typed.is_empty() && keys.write(&typed).await.is_err() {
                break;
            }
            if leave {
                let _ = detach.send(()).await;
                break;
            }
        }
    });
    let keys = terminal.keys();
    tokio::spawn(async move {
        while let Some(size) = resizes.recv().await {
            if keys.resize(size).await.is_err() {
                break;
            }
        }
    });
    let left = loop {
        tokio::select! {
            event = terminal.next() => match event {
                Ok(Some(Event::Output(data))) => {
                    let written = async {
                        output.write_all(&data).await?;
                        output.flush().await
                    };
                    if written.await.is_err() {
                        break Left::Closed;
                    }
                }
                Ok(Some(Event::Exit(status))) => {
                    drop(guard);
                    return Ok(status.as_shell_status());
                }
                Ok(Some(Event::TakenOver)) => break Left::TakenOver,
                // A lost tunnel leaves too; the Session runs on in the container.
                Ok(None) | Err(_) => break Left::Lost,
            },
            // Only the detach keys detach; the end of the input, which drops the sender, leaves
            // the Session attached until it ends.
            Some(()) = detached.recv() => break Left::Keys,
            Some(number) = signals.recv() => break Left::Signal(number),
        }
    };
    // The keys typed before the detach reach the shell first.
    if left.detaches() {
        terminal.detach().await;
    }
    drop(guard);
    report(left, id, true, &mut notes);
    Ok(left.status())
}

/// The keys that detach from a terminal Session, Ctrl-P Ctrl-Q unless the user names others, as
/// `docker attach` reads them. A first key followed by another passes on as both
/// (API-sessions-with-watchers §9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DetachKeys {
    keys: Vec<u8>,
    /// How many of the keys the last input ended with, held back until the next.
    matched: usize,
}

impl Default for DetachKeys {
    fn default() -> Self {
        Self {
            keys: vec![0x10, 0x11],
            matched: 0,
        }
    }
}

/// The variable that names the detach keys where `--detach-keys` does not.
pub(crate) const DETACH_KEYS_VARIABLE: &str = "BROOD_DETACH_KEYS";

impl DetachKeys {
    /// The keys of `docker`'s form: `ctrl-<letter>` or `ctrl-@`, `ctrl-[`, `ctrl-\\`, `ctrl-]`,
    /// `ctrl-^`, `ctrl-_`, and single characters, joined by commas.
    pub(crate) fn parse(text: &str) -> std::result::Result<Self, String> {
        let mut keys = Vec::new();
        for item in text.split(',') {
            let item = item.trim();
            let key = match item.strip_prefix("ctrl-") {
                Some(rest) if rest.len() == 1 => {
                    let c = rest.as_bytes()[0].to_ascii_uppercase();
                    if !(b'@'..=b'_').contains(&c) {
                        return Err(format!("no control key '{item}'"));
                    }
                    c & 0x1f
                }
                Some(_) => return Err(format!("no control key '{item}'")),
                None if item.len() == 1 && item.is_ascii() => item.as_bytes()[0],
                None => {
                    return Err(format!(
                        "no key '{item}'; a key is one character or ctrl-<x>"
                    ));
                }
            };
            keys.push(key);
        }
        Ok(Self { keys, matched: 0 })
    }

    /// The keys `--detach-keys` names, else the variable's, else Ctrl-P Ctrl-Q.
    pub(crate) fn chosen(flag: Option<&str>) -> std::result::Result<Self, String> {
        let env = std::env::var(DETACH_KEYS_VARIABLE).ok();
        match flag.or(env.as_deref()) {
            Some(text) => Self::parse(text)
                .map_err(|e| format!("the detach keys '{text}' cannot be read: {e}")),
            None => Ok(Self::default()),
        }
    }

    /// The bytes to type for `input`, and whether the user asked to detach. The bytes before the
    /// detach keys are typed; those after them are dropped.
    pub(crate) fn feed(&mut self, input: &[u8]) -> (Vec<u8>, bool) {
        let mut typed = Vec::with_capacity(input.len() + self.keys.len());
        for &byte in input {
            if byte == self.keys[self.matched] {
                self.matched += 1;
                if self.matched == self.keys.len() {
                    self.matched = 0;
                    return (typed, true);
                }
                continue;
            }
            // The keys held back were no detach: they go as typed, and this byte may start one.
            typed.extend_from_slice(&self.keys[..self.matched]);
            self.matched = 0;
            if byte == self.keys[0] {
                self.matched = 1;
                if self.keys.len() == 1 {
                    self.matched = 0;
                    return (typed, true);
                }
            } else {
                typed.push(byte);
            }
        }
        (typed, false)
    }
}

#[cfg(test)]
mod tests {
    //! The loops over an in-process server, in the pattern of the client's tests of Sessions.
    //! Verifies: API-sessions-with-watchers
    use std::sync::Arc;

    use super::*;
    use brood_server::{BroodService, Identity, serve_shared};

    fn server() -> Arc<BroodService> {
        Arc::new(BroodService::new(
            brood_client::PROTOCOL_VERSION,
            Identity::of_this_process(),
        ))
    }

    /// A connection to `server`, and the task that serves it, to abort as a lost tunnel.
    async fn connect_to(server: &Arc<BroodService>) -> (Connection, tokio::task::JoinHandle<()>) {
        let (client_end, server_end) = tokio::io::duplex(1024 * 1024);
        let served = tokio::spawn({
            let server = Arc::clone(server);
            async move {
                let _ = serve_shared(server_end, server).await;
            }
        });
        let connection = Connection::connect(client_end).await.expect("handshake");
        (connection, served)
    }

    fn sh(script: &str) -> Vec<String> {
        vec!["sh".into(), "-c".into(), script.into()]
    }

    const SIZE: Size = Size { rows: 24, cols: 80 };

    /// No signals, and no resizes: the channels stay open and empty.
    fn quiet<T>() -> (mpsc::Sender<T>, mpsc::Receiver<T>) {
        mpsc::channel(1)
    }

    /// Waits up to five seconds for the Session `id` to show `wanted` in the list.
    async fn until(connection: &mut Connection, id: u64, wanted: impl Fn(&SessionInfo) -> bool) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let listed = connection.sessions().await.unwrap();
            if listed.iter().any(|s| s.id == id && wanted(s)) {
                return;
            }
            assert!(std::time::Instant::now() < deadline, "{listed:?}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_command_passes_its_streams_and_its_status() {
        let (mut connection, _served) = connect_to(&server()).await;
        let process = connection
            .run_session(
                &sh("read l; echo \"got $l\"; echo err >&2; exit 4"),
                &[],
                "",
                false,
            )
            .await
            .unwrap();
        let (mut out, mut err, mut notes) = (Vec::new(), Vec::new(), Vec::new());
        let (_signal, signals) = quiet();
        let status = drive_process(
            process,
            false,
            Some(&b"typed\n"[..]),
            true,
            Outputs {
                output: &mut out,
                errors: &mut err,
                notes: &mut notes,
            },
            signals,
        )
        .await
        .unwrap();
        assert_eq!(status, 4);
        assert_eq!(String::from_utf8_lossy(&out), "got typed\n");
        assert_eq!(String::from_utf8_lossy(&err), "err\n");
        assert!(notes.is_empty(), "{}", String::from_utf8_lossy(&notes));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sigint_reaches_the_command_and_sigterm_leaves_it_with_143() {
        let server = server();
        let (mut connection, _served) = connect_to(&server).await;
        let script = "trap 'echo int; exit 9' INT; echo ready; while :; do sleep 0.1; done";
        let process = connection
            .run_session(&sh(script), &[], "", false)
            .await
            .unwrap();
        let (signal, signals) = quiet();
        // The output arrives through a pipe, so that SIGINT goes only once the trap is set.
        let (output, mut shown) = tokio::io::duplex(1024);
        let driven = tokio::spawn(async move {
            drive_process(
                process,
                false,
                None::<&[u8]>,
                true,
                Outputs {
                    output,
                    errors: tokio::io::sink(),
                    notes: Vec::new(),
                },
                signals,
            )
            .await
            .map_err(|e| e.to_string())
        });
        let mut seen = Vec::new();
        while !seen.ends_with(b"ready\n") {
            let mut byte = [0u8; 1];
            shown.read_exact(&mut byte).await.unwrap();
            seen.push(byte[0]);
        }
        signal.send(SIGINT).await.unwrap();
        assert_eq!(driven.await.unwrap().unwrap(), 9);
        let mut rest = String::new();
        shown.read_to_string(&mut rest).await.unwrap();
        assert_eq!(rest, "int\n");

        let process = connection
            .run_session(&sh("while :; do sleep 0.1; done"), &[], "", false)
            .await
            .unwrap();
        let id = process.id().unwrap();
        let (signal, signals) = quiet();
        signal.send(SIGTERM).await.unwrap();
        let mut notes = Vec::new();
        let status = drive_process(
            process,
            false,
            None::<&[u8]>,
            true,
            Outputs {
                output: tokio::io::sink(),
                errors: tokio::io::sink(),
                notes: &mut notes,
            },
            signals,
        )
        .await
        .unwrap();
        assert_eq!(status, 143);
        assert_eq!(
            String::from_utf8_lossy(&notes),
            format!("detached from Session {id}; `brood attach {id}` attaches to it again\n")
        );
        until(&mut connection, id, |s| s.exit.is_none() && !s.attached).await;
        end(server).await;
    }

    /// Ends the Sessions a test left running, as the end of the server does.
    async fn end(server: Arc<BroodService>) {
        tokio::task::spawn_blocking(move || server.sessions().end_all())
            .await
            .unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_takeover_leaves_with_1_and_says_so() {
        let server = server();
        let (mut first, _served) = connect_to(&server).await;
        let process = first
            .run_session(&sh("while :; do sleep 0.1; done"), &[], "", false)
            .await
            .unwrap();
        let id = process.id().unwrap();
        let (_signal, signals) = quiet();
        let mut notes = Vec::new();
        let driven = tokio::spawn(async move {
            let status = drive_process(
                process,
                false,
                None::<&[u8]>,
                false,
                Outputs {
                    output: tokio::io::sink(),
                    errors: tokio::io::sink(),
                    notes: &mut notes,
                },
                signals,
            )
            .await
            .unwrap();
            (status, notes)
        });
        let (mut second, _served) = connect_to(&server).await;
        let _held = second.attach_process(id).await.unwrap();
        let (status, notes) = driven.await.unwrap();
        assert_eq!(status, LEFT);
        assert_eq!(
            String::from_utf8_lossy(&notes),
            format!(
                "another client took Session {id} over; it runs on there, and `brood attach \
                 {id}` attaches to it again\n"
            )
        );
        // The second client holds the Session. A detach of the first could not be seen here: the
        // server ignores a detach from a client no longer attached.
        until(&mut second, id, |s| s.attached).await;
        end(server).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_lost_tunnel_leaves_with_1_and_names_it() {
        let server = server();
        let (mut connection, served) = connect_to(&server).await;
        let process = connection
            .run_session(&sh("while :; do sleep 0.1; done"), &[], "", false)
            .await
            .unwrap();
        let id = process.id().unwrap();
        served.abort();
        let (_signal, signals) = quiet();
        let mut notes = Vec::new();
        let status = drive_process(
            process,
            false,
            None::<&[u8]>,
            true,
            Outputs {
                output: tokio::io::sink(),
                errors: tokio::io::sink(),
                notes: &mut notes,
            },
            signals,
        )
        .await
        .unwrap();
        assert_eq!(status, LEFT);
        assert_eq!(
            String::from_utf8_lossy(&notes),
            format!(
                "the connection to the Brood Server ended\ndetached from Session {id}; `brood \
                 attach {id}` attaches to it again\n"
            )
        );
        end(server).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_end_of_piped_input_leaves_a_terminal_attached_until_its_shell_ends() {
        let (mut connection, _served) = connect_to(&server()).await;
        let terminal = connection
            .terminal_running("", SIZE, &sh("sleep 0.5; exit 3"), "")
            .await
            .unwrap();
        let (_signal, signals) = quiet();
        let (_resize, resizes) = quiet();
        let status = drive_terminal(
            terminal,
            Local {
                watch: false,
                keys: DetachKeys::default(),
                input: &b""[..],
                output: tokio::io::sink(),
                guard: (),
                notes: Vec::new(),
            },
            signals,
            resizes,
        )
        .await
        .unwrap();
        assert_eq!(status, 3);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_detach_keys_leave_with_0_after_the_keys_before_them_reached_the_shell() {
        let (mut connection, _served) = connect_to(&server()).await;
        // The shell ends with 5 once the line typed before the detach keys reached it.
        let script = "read l; [ \"$l\" = typed ] && exit 5; while :; do sleep 0.1; done";
        let terminal = connection
            .terminal_running("", SIZE, &sh(script), "")
            .await
            .unwrap();
        let id = terminal.id();
        let (_signal, signals) = quiet();
        let (_resize, resizes) = quiet();
        // The guard drops before brood's own lines, as the raw mode of a local terminal must: it
        // records how much of the lines was written when it dropped.
        let notes = Notes::default();
        let written_at_drop = Arc::new(std::sync::Mutex::new(None));
        struct Guard(Notes, Arc<std::sync::Mutex<Option<usize>>>);
        impl Drop for Guard {
            fn drop(&mut self) {
                *self.1.lock().unwrap() = Some(self.0.0.lock().unwrap().len());
            }
        }
        let guard = Guard(notes.clone(), Arc::clone(&written_at_drop));
        let status = drive_terminal(
            terminal,
            Local {
                watch: false,
                keys: DetachKeys::default(),
                input: &b"typed\n\x10\x11"[..],
                output: tokio::io::sink(),
                guard,
                notes: notes.clone(),
            },
            signals,
            resizes,
        )
        .await
        .unwrap();
        assert_eq!(status, 0);
        assert_eq!(
            *written_at_drop.lock().unwrap(),
            Some(0),
            "the guard dropped after brood wrote its lines, or never"
        );
        assert_eq!(
            String::from_utf8_lossy(&notes.0.lock().unwrap()),
            format!("\ndetached from Session {id}; `brood attach {id}` attaches to it again\n")
        );
        until(&mut connection, id, |s| {
            s.exit.map(|e| e.as_shell_status()) == Some(5)
        })
        .await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_watcher_types_nothing_and_its_detach_keys_leave_with_0() {
        //! Verifies: API-sessions-with-watchers G-18
        let server = server();
        let (mut connection, _served) = connect_to(&server).await;
        // The shell's first line decides its status: 5 if the watcher's line reached it.
        let script = "read l; [ \"$l\" = typed ] && exit 5; exit 7";
        let writer = connection
            .terminal_running("", SIZE, &sh(script), "")
            .await
            .unwrap();
        let id = writer.id();
        let (mut watching, _watched) = connect_to(&server).await;
        let watcher = watching.watch(id, SIZE).await.unwrap();
        let (_signal, signals) = quiet();
        let (_resize, resizes) = quiet();
        let notes = Notes::default();
        let status = drive_terminal(
            watcher,
            Local {
                watch: true,
                keys: DetachKeys::default(),
                input: &b"typed\n\x10\x11"[..],
                output: tokio::io::sink(),
                guard: (),
                notes: notes.clone(),
            },
            signals,
            resizes,
        )
        .await
        .unwrap();
        assert_eq!(status, 0);
        assert!(
            String::from_utf8_lossy(&notes.0.lock().unwrap()).contains("detached from Session"),
            "no detach line"
        );
        // Anything the watcher sent went before its detach, so before this line.
        writer.keys().write(b"other\n").await.unwrap();
        until(&mut connection, id, |s| {
            s.exit.map(|e| e.as_shell_status()) == Some(7)
        })
        .await;
    }

    /// brood's own lines, shared, so that a guard can see how much of them was written.
    #[derive(Clone, Default)]
    struct Notes(Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Notes {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(data);
            Ok(data.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn ctrl_p_ctrl_q_detaches_and_types_what_came_before() {
        let mut keys = DetachKeys::default();
        assert_eq!(keys.feed(b"ls\x10\x11rest"), (b"ls".to_vec(), true));
    }

    #[test]
    fn ctrl_p_and_another_key_pass_on_as_both() {
        let mut keys = DetachKeys::default();
        assert_eq!(keys.feed(b"a\x10b"), (b"a\x10b".to_vec(), false));
        assert_eq!(keys.feed(b"\x10\x10x"), (b"\x10\x10x".to_vec(), false));
    }

    #[test]
    fn a_ctrl_p_at_the_end_of_an_input_waits_for_the_next() {
        let mut keys = DetachKeys::default();
        assert_eq!(keys.feed(b"x\x10"), (b"x".to_vec(), false));
        assert_eq!(keys.feed(b"\x11"), (Vec::new(), true));
        let mut keys = DetachKeys::default();
        assert_eq!(keys.feed(b"\x10"), (Vec::new(), false));
        assert_eq!(keys.feed(b"y"), (b"\x10y".to_vec(), false));
    }

    #[test]
    fn detach_keys_of_dockers_form_are_read() {
        let keys = DetachKeys::parse("ctrl-x,x").unwrap();
        let mut feed = keys.clone();
        assert_eq!(feed.feed(b"ab\x18x"), (b"ab".to_vec(), true));
        // Ctrl-P is a key like any other now.
        let mut feed = keys.clone();
        assert_eq!(feed.feed(b"\x10\x18y"), (b"\x10\x18y".to_vec(), false));
        assert_eq!(DetachKeys::parse("ctrl-a,d").unwrap().keys, [0x01, b'd']);
        assert_eq!(DetachKeys::parse("ctrl-[").unwrap().keys, [0x1b]);
        for wrong in ["ctrl-", "ctrl-1", "ab", "", "ctrl-x,"] {
            assert!(DetachKeys::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn signals_are_read_by_name_and_number() {
        assert_eq!(signal_number("TERM"), Ok(SIGTERM));
        assert_eq!(signal_number("sigkill"), Ok(9));
        assert_eq!(signal_number("2"), Ok(SIGINT));
        assert!(signal_number("NOPE").unwrap_err().contains("NOPE"));
        assert!(signal_number("99").is_err());
    }

    #[test]
    fn a_single_detach_key_detaches_at_once() {
        let mut keys = DetachKeys::parse("ctrl-]").unwrap();
        assert_eq!(keys.feed(b"a\x1db"), (b"a".to_vec(), true));
    }

    #[test]
    fn every_way_of_leaving_has_its_status() {
        assert_eq!(Left::Keys.status(), 0);
        assert_eq!(Left::Signal(SIGTERM).status(), 143);
        for left in [Left::Lost, Left::Closed, Left::TakenOver] {
            assert_eq!(left.status(), LEFT);
        }
    }
}
