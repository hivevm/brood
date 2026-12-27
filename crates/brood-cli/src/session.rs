//! Driving a Session from brood's own streams: a command's from standard input, output, and
//! error, a terminal's from the local terminal. Both loops take their streams and the signals
//! brood receives as parameters, so that a test drives them over an in-process server
//! (API-sessions-resume-where-stopped §9).

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use brood_client::{
    ClientError, Connection, Control, Event, Keys, Process, ProcessEvent, SessionInfo, Size,
    Terminal,
};
use brood_core::{DockerBackend, open_tunnel, servers, workspace};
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
    /// The server holds the Session no more, as after another client received its exit.
    Gone,
    /// Through every try after a broken tunnel, a client wrote to the Session: another one, or
    /// this one's old connection, which the server had not let go.
    Held,
    /// The watcher fell behind the Session's output, and the server ended its attach.
    Behind,
}

impl Left {
    /// The status brood ends with: 0 for the detach keys, 128 and the signal's number for a
    /// signal, as a shell reports it, and `LEFT` otherwise.
    pub(crate) fn status(self) -> i32 {
        match self {
            Self::Keys => 0,
            Self::Signal(number) => 128 + number,
            Self::Lost
            | Self::Closed
            | Self::TakenOver
            | Self::Gone
            | Self::Held
            | Self::Behind => LEFT,
        }
    }

    /// What brood says before it names the Session to attach to again, where anything.
    fn cause(self) -> Option<String> {
        match self {
            Self::Lost => Some("the connection to the Brood Server ended".into()),
            Self::Closed => Some("the local terminal closed".into()),
            Self::Behind => Some("this watcher fell behind the Session's output".into()),
            Self::Keys | Self::Signal(_) | Self::TakenOver | Self::Gone | Self::Held => None,
        }
    }

    /// Whether the Session hears of the detach: not where it went, or another client holds it.
    fn detaches(self) -> bool {
        !matches!(
            self,
            Self::Lost | Self::TakenOver | Self::Gone | Self::Held | Self::Behind
        )
    }
}

/// Says to `notes` why brood left the Session `id`, and how to attach to it again. Where
/// `fresh` asks for it, the first line starts on a line of its own, below the terminal's last.
fn report(left: Left, id: u64, fresh: bool, notes: &mut impl std::io::Write) {
    let start = if fresh { "\n" } else { "" };
    let _ = if left == Left::Gone {
        writeln!(notes, "{start}Session {id} is gone from the Brood Server")
    } else if left == Left::Held {
        writeln!(
            notes,
            "{start}a client still writes to Session {id}: another one, or this one's old \
             connection, which the Brood Server has not let go; `brood attach {id}` takes it over"
        )
    } else if left == Left::TakenOver {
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

/// The container `given` names, a Workspace's name first (`workspace::resolve`), or the current
/// Workspace's, and a connection to its Brood Server.
pub(crate) async fn connect(given: Option<&str>) -> Result<(String, Connection)> {
    let backend = DockerBackend::connect()?;
    let container = workspace::resolve(&backend, given, &workspace::current_file()?).await?;
    let tunnel = open_tunnel(&backend, &container, &servers()?).await?;
    let mut connection = Connection::connect(tunnel).await?;
    connection.set_identity(run_identity());
    Ok((container, connection))
}

/// The identity of this run of `brood`, which every connection it opens names, so that a
/// reattach takes back its own attach (API-sessions-resume-where-stopped §3, §9).
pub(crate) fn run_identity() -> &'static str {
    static IDENTITY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    IDENTITY.get_or_init(brood_client::new_identity)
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
    /// The local terminal's size, which an attach after a broken tunnel sets.
    pub(crate) size: Size,
    pub(crate) input: I,
    /// The keys that detach.
    pub(crate) keys: DetachKeys,
    pub(crate) output: O,
    pub(crate) guard: G,
    pub(crate) notes: N,
}

/// Opens a new connection to the Brood Server of a Session, as after a broken tunnel.
pub(crate) type Connector =
    Box<dyn FnMut() -> Pin<Box<dyn Future<Output = Result<Connection>> + Send>> + Send>;

/// What a call that attaches again returns: the new connection, and the Session attached.
type Attaching<T> =
    Pin<Box<dyn Future<Output = std::result::Result<(Connection, T), ClientError>> + Send>>;

/// How long brood tries to attach again after its tunnel broke
/// (API-sessions-resume-where-stopped §9).
pub(crate) const REATTACH_WITHIN: Duration = Duration::from_secs(30);

/// The first pause between two tries to attach again, which doubles up to `LONGEST_PAUSE`.
const FIRST_PAUSE: Duration = Duration::from_millis(250);
const LONGEST_PAUSE: Duration = Duration::from_secs(4);

/// How a loop attaches to its Session again after a broken tunnel: by `connect`, for up to
/// `within`. Without a connector, a broken tunnel leaves at once.
pub(crate) struct Reattach {
    connect: Option<Connector>,
    within: Duration,
}

impl Reattach {
    /// A broken tunnel leaves at once.
    #[cfg(test)]
    pub(crate) fn never() -> Self {
        Self {
            connect: None,
            within: Duration::ZERO,
        }
    }

    /// A broken tunnel is opened again by `connect`, for up to `within`.
    pub(crate) fn by(connect: Connector, within: Duration) -> Self {
        Self {
            connect: Some(connect),
            within,
        }
    }

    /// Tries to attach to the Session `id` again by `attach` over a new connection, with a
    /// growing pause between tries, until it attached or `within` passed. A signal to brood, or
    /// the detach keys on `detached`, end the tries, as does a Session the server no longer
    /// holds. `line` ends brood's own lines, `\r\n` on a raw terminal.
    async fn again<T>(
        &mut self,
        id: u64,
        writer: bool,
        signals: &mut mpsc::Receiver<i32>,
        detached: &mut mpsc::Receiver<()>,
        (notes, line): (&mut impl std::io::Write, &str),
        mut attach: impl FnMut(Connection) -> Attaching<T>,
    ) -> std::result::Result<(Connection, T), Left> {
        let Some(connect) = self.connect.as_mut() else {
            return Err(Left::Lost);
        };
        let _ = write!(
            notes,
            "{line}the connection to the Brood Server ended; attaching to Session {id} again …{line}"
        );
        let _ = notes.flush();
        let deadline = tokio::time::Instant::now() + self.within;
        let mut pause = FIRST_PAUSE;
        // Whether the last try found a client of another identity writing to the Session, one
        // that took it over while the tunnel was broken. A writer takes nothing back from it.
        let mut taken = false;
        loop {
            let tried = async {
                let Ok(mut connection) = connect().await else {
                    return Err(Left::Lost);
                };
                let listed = connection.sessions().await.map_err(|_| Left::Lost)?;
                match listed.iter().find(|s| s.id == id) {
                    None => return Err(Left::Gone),
                    // A writer of another identity keeps the Session; this client's own old
                    // attach, which the server still holds, is taken back at once. The server
                    // decides this too, by `reclaim`; the list decides it for an older server,
                    // which ignores `reclaim` under the same protocol version.
                    Some(info)
                        if writer && info.attached && info.writer != connection.identity() =>
                    {
                        return Err(Left::TakenOver);
                    }
                    Some(_) => {}
                }
                // The server refuses the attach where another client came to write since the
                // list: the reattach takes nothing back from it.
                attach(connection).await.map_err(|e| {
                    if e.is_not_found() {
                        Left::Gone
                    } else if e.is_taken() {
                        Left::TakenOver
                    } else {
                        Left::Lost
                    }
                })
            };
            let tried = tokio::select! {
                tried = tokio::time::timeout_at(deadline, tried) => tried,
                Some(number) = signals.recv() => return Err(Left::Signal(number)),
                Some(()) = detached.recv() => return Err(Left::Keys),
            };
            let given_up = if taken { Left::Held } else { Left::Lost };
            match tried {
                Err(_) => return Err(given_up),
                Ok(Ok(attached)) => {
                    let _ = write!(notes, "attached to Session {id} again{line}");
                    let _ = notes.flush();
                    return Ok(attached);
                }
                // The server holds no such Session any more: no try can attach to it.
                Ok(Err(Left::Gone)) => return Err(Left::Gone),
                Ok(Err(left)) => taken = left == Left::TakenOver,
            }
            let given_up = if taken { Left::Held } else { Left::Lost };
            let wait = pause.min(deadline.saturating_duration_since(tokio::time::Instant::now()));
            if wait.is_zero() {
                return Err(given_up);
            }
            pause = (pause * 2).min(LONGEST_PAUSE);
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                Some(number) = signals.recv() => return Err(Left::Signal(number)),
                Some(()) = detached.recv() => return Err(Left::Keys),
            }
        }
    }
}

/// Joins a process Session to brood's streams until it ends, another client takes it over, or
/// brood leaves it. `SIGINT` goes to the command; another signal leaves. A broken tunnel attaches
/// again by `reattach`, and leaves once that fails. `input` goes to the command where given, and
/// its end closes the command's input where `close` asks for it: an attach leaves the input open,
/// for the next client.
pub(crate) async fn drive_process<I, O, E, N>(
    mut process: Process,
    watch: bool,
    input: Option<I>,
    close: bool,
    outputs: Outputs<O, E, N>,
    mut signals: mpsc::Receiver<i32>,
    mut reattach: Reattach,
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
    // The input goes to the control of the current tunnel. What a broken tunnel did not take
    // goes to the next.
    let (control, current) = tokio::sync::watch::channel(process.control());
    tokio::spawn(forward_input(input, close, current));
    // A process has no detach keys; the sender stays, so that the channel stays empty.
    let (_no_keys, mut no_detach) = mpsc::channel::<()>(1);
    // The connection a reattach opened, held while the Session is attached through it.
    let mut _held = None;
    let mut gone = false;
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
                            // A watcher signals nothing; it leaves
                            // (API-sessions-resume-where-stopped §3).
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
                Err(e) if e.fell_behind() => break Left::Behind,
                // A broken tunnel attaches again; the command runs on in the container.
                Ok(None) | Err(_) => {
                    let after = process.received();
                    let tried = reattach
                        .again(id, !watch, &mut signals, &mut no_detach, (&mut notes, "\n"), |mut c| {
                            Box::pin(async move {
                                let p = c.reattach_process(id, watch, after).await?;
                                Ok((c, p))
                            })
                        })
                        .await;
                    match tried {
                        Ok((connection, attached)) => {
                            _held = Some(connection);
                            process = attached;
                            let _ = control.send(process.control());
                        }
                        Err(left) => {
                            gone = true;
                            break left;
                        }
                    }
                }
            },
            Some(number) = signals.recv() => {
                // A watcher's Ctrl-C leaves, since it signals nothing
                // (API-sessions-resume-where-stopped §3).
                if number == SIGINT && !watch {
                    let _ = process.control().signal(SIGINT).await;
                } else {
                    break Left::Signal(number);
                }
            }
        }
    };
    if left.detaches() && !gone {
        process.detach().await;
    }
    report(left, id, false, &mut notes);
    Ok(left.status())
}

/// Sends `input` to the command through the control `current` names, and closes the command's
/// input at its end where `close` asks for it. What a control refuses, as a broken tunnel's does,
/// waits for the next control.
async fn forward_input<I: AsyncRead + Unpin>(
    input: Option<I>,
    close: bool,
    mut current: tokio::sync::watch::Receiver<Control>,
) {
    let mut buffer = vec![0u8; 16 * 1024];
    if let Some(mut input) = input {
        loop {
            match input.read(&mut buffer).await {
                Ok(n) if n > 0 => loop {
                    let control = current.borrow_and_update().clone();
                    if control.write(&buffer[..n]).await.is_ok() {
                        break;
                    }
                    if current.changed().await.is_err() {
                        return;
                    }
                },
                _ => break,
            }
        }
    }
    if close {
        loop {
            let control = current.borrow_and_update().clone();
            if control.close_stdin().await.is_ok() || current.changed().await.is_err() {
                return;
            }
        }
    }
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
/// over, or brood leaves it: on the detach keys, a signal, or a closed local terminal. A broken
/// tunnel attaches again by `reattach`, and leaves once that fails. The end of `input` leaves the
/// Session attached until it ends. `guard` drops before brood writes its own lines to `notes`, so
/// that a guard of the local terminal's raw mode gives the lines their line ends back.
pub(crate) async fn drive_terminal<I, O, G, N>(
    mut terminal: Terminal,
    local: Local<I, O, G, N>,
    mut signals: mpsc::Receiver<i32>,
    mut resizes: mpsc::Receiver<Size>,
    mut reattach: Reattach,
) -> Result<i32>
where
    I: AsyncRead + Unpin + Send + 'static,
    O: AsyncWrite + Unpin,
    N: std::io::Write,
{
    let Local {
        watch,
        size: mut last_size,
        input,
        keys: detach_keys,
        mut output,
        guard,
        mut notes,
    } = local;
    let id = terminal.id();
    // A channel, not a oneshot: the loop below polls it again after its sender is gone.
    let (detach, mut detached) = mpsc::channel::<()>(1);
    // What is typed goes to the keys of the current tunnel; what a broken tunnel did not take
    // goes to the next.
    let (keys, current) = tokio::sync::watch::channel(terminal.keys());
    tokio::spawn(forward_keys(input, detach_keys, watch, current, detach));
    // The connection a reattach opened, held while the Session is attached through it.
    let mut _held = None;
    let mut gone = false;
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
                Err(e) if e.fell_behind() => break Left::Behind,
                // A broken tunnel attaches again; the Session runs on in the container.
                Ok(None) | Err(_) => {
                    let after = terminal.received();
                    let tried = reattach
                        .again(id, !watch, &mut signals, &mut detached, (&mut notes, "\r\n"), |mut c| {
                            Box::pin(async move {
                                let t = c.reattach(id, last_size, watch, after).await?;
                                Ok((c, t))
                            })
                        })
                        .await;
                    match tried {
                        Ok((connection, attached)) => {
                            _held = Some(connection);
                            terminal = attached;
                            let _ = keys.send(terminal.keys());
                        }
                        Err(left) => {
                            gone = true;
                            break left;
                        }
                    }
                }
            },
            Some(size) = resizes.recv() => {
                last_size = size;
                let _ = terminal.keys().resize(size).await;
            }
            // Only the detach keys detach; the end of the input, which drops the sender, leaves
            // the Session attached until it ends.
            Some(()) = detached.recv() => break Left::Keys,
            Some(number) = signals.recv() => break Left::Signal(number),
        }
    };
    // The keys typed before the detach reach the shell first.
    if left.detaches() && !gone {
        terminal.detach().await;
    }
    drop(guard);
    report(left, id, true, &mut notes);
    Ok(left.status())
}

/// Sends what is typed on `input` to the terminal whose keys `current` names, and on `detach`
/// once the detach keys came, after every key before them went. A watcher's keys go nowhere but
/// to the detach keys. What keys refuse, as a broken tunnel's do, waits for the next keys while
/// the input is still read for the detach keys.
async fn forward_keys<I: AsyncRead + Unpin>(
    mut input: I,
    mut filter: DetachKeys,
    watch: bool,
    mut current: tokio::sync::watch::Receiver<Keys>,
    detach: mpsc::Sender<()>,
) {
    let mut buffer = vec![0u8; 4096];
    let mut pending: Vec<u8> = Vec::new();
    let mut ended = false;
    loop {
        if !pending.is_empty() {
            let keys = current.borrow_and_update().clone();
            if keys.write(&pending).await.is_ok() {
                pending.clear();
                continue;
            }
            // No tunnel takes them: wait for the next, and watch for the detach keys meanwhile.
            tokio::select! {
                changed = current.changed() => if changed.is_err() {
                    return;
                },
                read = input.read(&mut buffer), if !ended => match read {
                    Ok(n) if n > 0 => {
                        let (typed, leave) = filter.feed(&buffer[..n]);
                        if leave {
                            let _ = detach.send(()).await;
                            return;
                        }
                        if !watch {
                            pending.extend_from_slice(&typed);
                        }
                    }
                    _ => ended = true,
                },
            }
            continue;
        }
        if ended {
            return;
        }
        match input.read(&mut buffer).await {
            Ok(n) if n > 0 => {
                let (typed, leave) = filter.feed(&buffer[..n]);
                if !watch {
                    pending.extend_from_slice(&typed);
                }
                if leave {
                    // The keys before the detach keys go first.
                    if !pending.is_empty() {
                        let keys = current.borrow_and_update().clone();
                        let _ = keys.write(&pending).await;
                    }
                    let _ = detach.send(()).await;
                    return;
                }
            }
            _ => ended = true,
        }
    }
}

/// The keys that detach from a terminal Session, Ctrl-P Ctrl-Q unless the user names others, as
/// `docker attach` reads them. A first key followed by another passes on as both
/// (API-sessions-resume-where-stopped §9).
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
    //! Verifies: API-sessions-resume-where-stopped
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
            Reattach::never(),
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
                Reattach::never(),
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
            Reattach::never(),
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
                Reattach::never(),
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

    /// A connector to `server` that counts its tries, and fails while `refuse` says so.
    fn connector(
        server: &Arc<BroodService>,
        refuse: Arc<std::sync::atomic::AtomicBool>,
        tries: Arc<std::sync::atomic::AtomicUsize>,
    ) -> Connector {
        connector_as(server, refuse, tries, None)
    }

    /// `connector`, whose connections name `identity` where it is given.
    fn connector_as(
        server: &Arc<BroodService>,
        refuse: Arc<std::sync::atomic::AtomicBool>,
        tries: Arc<std::sync::atomic::AtomicUsize>,
        identity: Option<&'static str>,
    ) -> Connector {
        let server = Arc::clone(server);
        Box::new(move || {
            let server = Arc::clone(&server);
            let refuse = Arc::clone(&refuse);
            tries.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Box::pin(async move {
                if refuse.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("no tunnel".into());
                }
                let mut connection = connect_to(&server).await.0;
                if let Some(identity) = identity {
                    connection.set_identity(identity);
                }
                Ok(connection)
            })
        })
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_broken_tunnel_attaches_again_and_the_output_comes_once() {
        //! Verifies: API-sessions-resume-where-stopped G-21
        let server = server();
        let (mut connection, served) = connect_to(&server).await;
        let process = connection
            .run_session(&sh("echo one; sleep 1.5; echo two; exit 4"), &[], "", false)
            .await
            .unwrap();
        let id = process.id().unwrap();
        // The tunnel breaks after `one`, and opens again on the second try.
        let refuse = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let tries = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let reattach = Reattach::by(
            connector(&server, Arc::clone(&refuse), Arc::clone(&tries)),
            REATTACH_WITHIN,
        );
        tokio::spawn({
            let refuse = Arc::clone(&refuse);
            async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                served.abort();
                tokio::time::sleep(Duration::from_millis(100)).await;
                refuse.store(false, std::sync::atomic::Ordering::SeqCst);
            }
        });
        let (_signal, signals) = quiet();
        let mut out = Vec::new();
        let mut notes = Vec::new();
        let status = drive_process(
            process,
            false,
            None::<&[u8]>,
            true,
            Outputs {
                output: &mut out,
                errors: tokio::io::sink(),
                notes: &mut notes,
            },
            signals,
            reattach,
        )
        .await
        .unwrap();
        assert_eq!(status, 4);
        assert_eq!(String::from_utf8_lossy(&out), "one\ntwo\n");
        assert!(tries.load(std::sync::atomic::Ordering::SeqCst) >= 2);
        assert_eq!(
            String::from_utf8_lossy(&notes),
            format!(
                "\nthe connection to the Brood Server ended; attaching to Session {id} again …\n\
                 attached to Session {id} again\n"
            )
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_terminal_attaches_again_after_a_broken_tunnel() {
        //! Verifies: API-sessions-resume-where-stopped G-21
        let server = server();
        let (mut connection, served) = connect_to(&server).await;
        let terminal = connection
            .terminal_running("", SIZE, &sh("sleep 1; echo late; exit 3"), "")
            .await
            .unwrap();
        let tries = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let reattach = Reattach::by(
            connector(&server, Arc::default(), Arc::clone(&tries)),
            REATTACH_WITHIN,
        );
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            served.abort();
        });
        let (_signal, signals) = quiet();
        let (_resize, resizes) = quiet();
        let mut out = Vec::new();
        let status = drive_terminal(
            terminal,
            Local {
                watch: false,
                size: SIZE,
                keys: DetachKeys::default(),
                input: tokio::io::empty(),
                output: &mut out,
                guard: (),
                notes: Vec::new(),
            },
            signals,
            resizes,
            reattach,
        )
        .await
        .unwrap();
        assert_eq!(status, 3);
        assert_eq!(String::from_utf8_lossy(&out).matches("late").count(), 1);
        assert_eq!(tries.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_tunnel_that_does_not_open_again_leaves_with_1_once_the_time_is_up() {
        //! Verifies: API-sessions-resume-where-stopped G-21
        let server = server();
        let (mut connection, served) = connect_to(&server).await;
        let process = connection
            .run_session(&sh("while :; do sleep 0.1; done"), &[], "", false)
            .await
            .unwrap();
        let id = process.id().unwrap();
        let tries = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let refuse = Arc::new(std::sync::atomic::AtomicBool::new(true));
        // A second stands in for the 30 seconds.
        let reattach = Reattach::by(
            connector(&server, refuse, Arc::clone(&tries)),
            Duration::from_secs(1),
        );
        served.abort();
        let (_signal, signals) = quiet();
        let mut notes = Vec::new();
        let started = std::time::Instant::now();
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
            reattach,
        )
        .await
        .unwrap();
        assert_eq!(status, LEFT);
        assert!(
            started.elapsed() >= Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
        // 250, 500 ms, then the rest of the second: three tries at least.
        assert!(tries.load(std::sync::atomic::Ordering::SeqCst) >= 3);
        assert_eq!(
            String::from_utf8_lossy(&notes),
            format!(
                "\nthe connection to the Brood Server ended; attaching to Session {id} again …\n\
                 the connection to the Brood Server ended\ndetached from Session {id}; `brood \
                 attach {id}` attaches to it again\n"
            )
        );
        end(server).await;
    }

    /// Drives the process Session of `process` with a tunnel that broke, attaching again to
    /// `server` for up to a second, and returns brood's status and lines.
    async fn driven_after_a_break(server: &Arc<BroodService>, process: Process) -> (i32, String) {
        let reattach = Reattach::by(
            connector(server, Arc::default(), Arc::default()),
            Duration::from_secs(1),
        );
        let (_signal, signals) = quiet();
        let mut notes = Vec::new();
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
            reattach,
        )
        .await
        .unwrap();
        (status, String::from_utf8_lossy(&notes).into_owned())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_client_that_writes_during_the_tries_keeps_the_session() {
        //! Verifies: API-sessions-resume-where-stopped G-21
        let server = server();
        let (mut connection, served) = connect_to(&server).await;
        let process = connection
            .run_session(&sh("while :; do sleep 0.1; done"), &[], "", false)
            .await
            .unwrap();
        let id = process.id().unwrap();
        served.abort();
        // Another client attaches to write while the tunnel is broken.
        let (mut other, _other_served) = connect_to(&server).await;
        let mut kept = other.attach_process(id).await.unwrap();
        let (status, notes) = driven_after_a_break(&server, process).await;
        assert_eq!(status, LEFT);
        assert!(
            notes.contains("a client still writes to Session"),
            "{notes}"
        );
        // The other client was not taken over.
        let still = tokio::time::timeout(Duration::from_millis(300), kept.next()).await;
        assert!(still.is_err(), "the other client heard {still:?}");
        end(server).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_reattach_takes_back_its_own_attach_at_once() {
        //! Verifies: API-sessions-resume-where-stopped G-21
        let server = server();
        let (mut connection, served) = connect_to(&server).await;
        connection.set_identity("this-run");
        let process = connection
            .run_session(&sh("echo one; read l; echo two"), &[], "", false)
            .await
            .unwrap();
        let id = process.id().unwrap();
        served.abort();
        // The server still holds an attach of this client's identity, as it holds a dead one
        // whose relay has not ended.
        let (mut stale, _stale_served) = connect_to(&server).await;
        stale.set_identity("this-run");
        let _held = stale.attach_process(id).await.unwrap();
        until(&mut stale, id, |s| s.attached && s.writer == "this-run").await;

        let tries = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let reattach = Reattach::by(
            connector_as(
                &server,
                Arc::default(),
                Arc::clone(&tries),
                Some("this-run"),
            ),
            REATTACH_WITHIN,
        );
        let (_signal, signals) = quiet();
        let mut out = Vec::new();
        let mut notes = Vec::new();
        let status = tokio::time::timeout(
            Duration::from_secs(10),
            drive_process(
                process,
                false,
                Some(&b"\n"[..]),
                true,
                Outputs {
                    output: &mut out,
                    errors: tokio::io::sink(),
                    notes: &mut notes,
                },
                signals,
                reattach,
            ),
        )
        .await
        .expect("the reattach took its own attach back")
        .unwrap();
        assert_eq!(status, 0, "{}", String::from_utf8_lossy(&notes));
        assert_eq!(String::from_utf8_lossy(&out), "one\ntwo\n");
        assert_eq!(tries.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_session_gone_during_the_tries_is_named_so() {
        //! Verifies: API-sessions-resume-where-stopped G-21
        let server = server();
        let (mut connection, served) = connect_to(&server).await;
        let process = connection
            .run_session(&sh("read l; exit 3"), &[], "", false)
            .await
            .unwrap();
        let id = process.id().unwrap();
        served.abort();
        // Another client ends it and receives its exit: the server lets it go.
        let (mut other, _other_served) = connect_to(&server).await;
        let ended = other.attach_process(id).await.unwrap();
        ended.control().write(b"\n").await.unwrap();
        let mut ended = ended;
        while !matches!(ended.next().await.unwrap(), Some(ProcessEvent::Exit(_))) {}
        until_gone(&mut other, id).await;
        let (status, notes) = driven_after_a_break(&server, process).await;
        assert_eq!(status, LEFT);
        assert!(
            notes.ends_with(&format!("Session {id} is gone from the Brood Server\n")),
            "{notes}"
        );
    }

    async fn until_gone(connection: &mut Connection, id: u64) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while connection
            .sessions()
            .await
            .unwrap()
            .iter()
            .any(|s| s.id == id)
        {
            assert!(std::time::Instant::now() < deadline, "the Session stayed");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sigterm_ends_the_tries_with_143() {
        //! Verifies: API-sessions-resume-where-stopped G-21
        let server = server();
        let (mut connection, served) = connect_to(&server).await;
        let process = connection
            .run_session(&sh("while :; do sleep 0.1; done"), &[], "", false)
            .await
            .unwrap();
        let tries = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let refuse = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let reattach = Reattach::by(
            connector(&server, refuse, Arc::clone(&tries)),
            REATTACH_WITHIN,
        );
        served.abort();
        let (signal, signals) = mpsc::channel(1);
        // SIGTERM once the tries began.
        tokio::spawn({
            let tries = Arc::clone(&tries);
            async move {
                while tries.load(std::sync::atomic::Ordering::SeqCst) == 0 {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                let _ = signal.send(SIGTERM).await;
            }
        });
        let status = tokio::time::timeout(
            Duration::from_secs(10),
            drive_process(
                process,
                false,
                None::<&[u8]>,
                true,
                Outputs {
                    output: tokio::io::sink(),
                    errors: tokio::io::sink(),
                    notes: Vec::new(),
                },
                signals,
                reattach,
            ),
        )
        .await
        .expect("SIGTERM ended the tries")
        .unwrap();
        assert_eq!(status, 143);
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
            Reattach::never(),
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
                size: SIZE,
                keys: DetachKeys::default(),
                input: &b""[..],
                output: tokio::io::sink(),
                guard: (),
                notes: Vec::new(),
            },
            signals,
            resizes,
            Reattach::never(),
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
                size: SIZE,
                keys: DetachKeys::default(),
                input: &b"typed\n\x10\x11"[..],
                output: tokio::io::sink(),
                guard,
                notes: notes.clone(),
            },
            signals,
            resizes,
            Reattach::never(),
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
        //! Verifies: API-sessions-resume-where-stopped G-20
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
                size: SIZE,
                keys: DetachKeys::default(),
                input: &b"typed\n\x10\x11"[..],
                output: tokio::io::sink(),
                guard: (),
                notes: notes.clone(),
            },
            signals,
            resizes,
            Reattach::never(),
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
        for left in [
            Left::Lost,
            Left::Closed,
            Left::TakenOver,
            Left::Gone,
            Left::Held,
            Left::Behind,
        ] {
            assert_eq!(left.status(), LEFT);
        }
    }
}
