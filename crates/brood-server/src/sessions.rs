//! The Sessions of a Brood Server: terminals and processes that outlive the call that started
//! them, which one client at a time attaches to (API-sessions-resume-where-stopped).

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::os::fd::AsFd;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use brood_proto::v1::{
    Detached, ProcessExit, ProcessOutput, SessionInfo, TakenOver, TerminalExit, TerminalOutput,
    TerminalSize, process_output, terminal_output,
};
use rustix::process::{Pid, Signal};
use tokio::sync::mpsc;
use tonic::Status;

/// How much output a Session keeps for the next attach (API-sessions-resume-where-stopped §4).
pub const KEPT: usize = 1024 * 1024;

/// How long the end of the server gives its Sessions after `SIGHUP`, before `SIGKILL`.
const END_WAIT: Duration = Duration::from_secs(2);

/// The Sessions of one Brood Server, shared by every connection.
#[derive(Default)]
pub struct Sessions {
    table: Mutex<Table>,
}

#[derive(Default)]
struct Table {
    next: u64,
    sessions: HashMap<u64, Arc<Session>>,
}

/// What a Session runs.
pub(crate) enum Kind {
    /// A shell on a pseudo-terminal, whose controlling side this is.
    Terminal(File),
    /// A command with its standard streams piped.
    Process,
}

/// A piece of a Session's output.
#[derive(Clone)]
pub(crate) enum Chunk {
    Terminal(Vec<u8>),
    Stdout(Vec<u8>),
    Stderr(Vec<u8>),
}

impl Chunk {
    fn len(&self) -> usize {
        match self {
            Self::Terminal(d) | Self::Stdout(d) | Self::Stderr(d) => d.len(),
        }
    }

    /// Drops the first `n` bytes.
    fn skip(&mut self, n: usize) {
        match self {
            Self::Terminal(d) | Self::Stdout(d) | Self::Stderr(d) => {
                d.drain(..n.min(d.len()));
            }
        }
    }
}

/// How a Session's process ended: its exit code, or the signal that ended it with code 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Exit {
    pub(crate) code: i32,
    pub(crate) signal: i32,
}

/// How long the exit waits for room in the queue of a watcher behind.
const EXIT_TO_WATCHER: Duration = Duration::from_secs(2);

/// Why the call of a watcher that fell behind ends.
pub(crate) const FELL_BEHIND: &str = "this watcher fell behind the Session's output";

/// What the server tells the client attached.
enum Message {
    Session(u64),
    /// Where in all the output the chunks that follow start.
    From(u64),
    Chunk(Chunk),
    Exit(Exit),
    TakenOver,
    Detached,
}

/// The output of a call attached to a Session, by the kind of the call.
#[derive(Clone)]
pub(crate) enum Client {
    Terminal(mpsc::Sender<Result<TerminalOutput, Status>>),
    Process(mpsc::Sender<Result<ProcessOutput, Status>>),
}

/// Why a message did not go to a client.
enum Unsent {
    Full(Message),
    Closed,
}

impl Client {
    fn try_send(&self, message: Message) -> Result<(), Unsent> {
        use mpsc::error::TrySendError;
        match self {
            Self::Terminal(output) => match output.try_send(Ok(terminal(&message))) {
                Ok(()) => Ok(()),
                Err(TrySendError::Full(_)) => Err(Unsent::Full(message)),
                Err(TrySendError::Closed(_)) => Err(Unsent::Closed),
            },
            Self::Process(output) => match output.try_send(Ok(process(&message))) {
                Ok(()) => Ok(()),
                Err(TrySendError::Full(_)) => Err(Unsent::Full(message)),
                Err(TrySendError::Closed(_)) => Err(Unsent::Closed),
            },
        }
    }

    async fn send(&self, message: Message) {
        match self {
            Self::Terminal(output) => {
                let _ = output.send(Ok(terminal(&message))).await;
            }
            Self::Process(output) => {
                let _ = output.send(Ok(process(&message))).await;
            }
        }
    }
}

fn terminal(message: &Message) -> TerminalOutput {
    use terminal_output::Output;
    let output = match message {
        Message::Session(id) => Output::Session(*id),
        Message::From(offset) => Output::From(*offset),
        Message::Chunk(Chunk::Terminal(d) | Chunk::Stdout(d) | Chunk::Stderr(d)) => {
            Output::Data(d.clone())
        }
        Message::Exit(exit) => Output::Exit(TerminalExit {
            code: exit.code,
            signal: exit.signal,
        }),
        Message::TakenOver => Output::TakenOver(TakenOver {}),
        Message::Detached => Output::Detached(Detached {}),
    };
    TerminalOutput {
        output: Some(output),
    }
}

fn process(message: &Message) -> ProcessOutput {
    use process_output::Output;
    let output = match message {
        Message::Session(id) => Output::Session(*id),
        Message::From(offset) => Output::From(*offset),
        Message::Chunk(Chunk::Stdout(d) | Chunk::Terminal(d)) => Output::Stdout(d.clone()),
        Message::Chunk(Chunk::Stderr(d)) => Output::Stderr(d.clone()),
        Message::Exit(exit) => Output::Exit(ProcessExit {
            code: exit.code,
            signal: exit.signal,
        }),
        Message::TakenOver => Output::TakenOver(TakenOver {}),
        Message::Detached => Output::Detached(Detached {}),
    };
    ProcessOutput {
        output: Some(output),
    }
}

/// A Session: a process, its kept output, and the client attached.
pub(crate) struct Session {
    id: u64,
    kind: Kind,
    /// The process group, which the shell or the command leads.
    group: Pid,
    command: Vec<String>,
    started: u64,
    keys: Mutex<Option<std::sync::mpsc::Sender<Vec<u8>>>>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The kept output, each chunk with its number in the order of all output.
    kept: VecDeque<(u64, Chunk)>,
    kept_len: usize,
    /// The number of the last chunk of output.
    seq: u64,
    /// The bytes of output the Session ever wrote, the kept and the dropped.
    written: u64,
    /// The client that writes, where one is attached.
    attached: Option<Attached>,
    /// The clients that watch (API-sessions-resume-where-stopped §3).
    watchers: Vec<Attached>,
    next_token: u64,
    exit: Option<Exit>,
}

/// A client attached. It is live once the output kept for it went out: until then, new output
/// waits in the kept output, so that it comes after the older.
struct Attached {
    token: u64,
    client: Client,
    /// The identity its attach named, which a reattach of the same client names again.
    identity: String,
    live: bool,
    /// Wakes the client's call to end it, as a watcher that fell behind loses its attach.
    ended: Arc<tokio::sync::Notify>,
}

impl State {
    /// Whether the client of `token` writes.
    fn is_attached(&self, token: u64) -> bool {
        self.attached.as_ref().is_some_and(|a| a.token == token)
    }

    /// Whether the client of `token` writes or watches.
    fn is_client(&self, token: u64) -> bool {
        self.is_attached(token) || self.watchers.iter().any(|w| w.token == token)
    }

    fn client_mut(&mut self, token: u64) -> Option<&mut Attached> {
        if self.is_attached(token) {
            return self.attached.as_mut();
        }
        self.watchers.iter_mut().find(|w| w.token == token)
    }

    /// The writer of the live attach.
    fn live(&self) -> Option<(u64, Client)> {
        self.attached
            .as_ref()
            .filter(|a| a.live)
            .map(|a| (a.token, a.client.clone()))
    }

    /// The watchers whose attach is live.
    fn live_watchers(&self) -> Vec<(u64, Client)> {
        self.watchers
            .iter()
            .filter(|w| w.live)
            .map(|w| (w.token, w.client.clone()))
            .collect()
    }

    /// Takes the client of `token` away, a writer or a watcher.
    fn take(&mut self, token: u64) -> Option<Attached> {
        if self.is_attached(token) {
            return self.attached.take();
        }
        let at = self.watchers.iter().position(|w| w.token == token)?;
        Some(self.watchers.remove(at))
    }
}

impl Sessions {
    /// The number of Sessions held.
    pub fn len(&self) -> usize {
        self.table.lock().unwrap().sessions.len()
    }

    /// Whether no Session is held.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The Sessions, by id.
    pub fn list(&self) -> Vec<SessionInfo> {
        let table = self.table.lock().unwrap();
        let mut list: Vec<SessionInfo> = table
            .sessions
            .values()
            .map(|session| {
                let state = session.state.lock().unwrap();
                SessionInfo {
                    id: session.id,
                    kind: match session.kind {
                        Kind::Terminal(_) => "terminal".into(),
                        Kind::Process => "process".into(),
                    },
                    command: session.command.clone(),
                    started: session.started,
                    attached: state.attached.is_some(),
                    watchers: state.watchers.len() as u32,
                    writer: state
                        .attached
                        .as_ref()
                        .map(|a| a.identity.clone())
                        .unwrap_or_default(),
                    exit: state.exit.map(|exit| TerminalExit {
                        code: exit.code,
                        signal: exit.signal,
                    }),
                }
            })
            .collect();
        list.sort_by_key(|info| info.id);
        list
    }

    pub(crate) fn get(&self, id: u64) -> Option<Arc<Session>> {
        self.table.lock().unwrap().sessions.get(&id).cloned()
    }

    /// The id of the next Session, which its process gets before the Session is held.
    pub(crate) fn next_id(&self) -> u64 {
        let mut table = self.table.lock().unwrap();
        table.next += 1;
        table.next
    }

    /// Holds a new Session `id` of the process group `group`, whose input goes to `keys`.
    pub(crate) fn insert(
        &self,
        id: u64,
        kind: Kind,
        group: Pid,
        keys: std::sync::mpsc::Sender<Vec<u8>>,
        command: Vec<String>,
    ) -> Arc<Session> {
        let mut table = self.table.lock().unwrap();
        let session = Arc::new(Session {
            id,
            kind,
            group,
            command,
            started: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            keys: Mutex::new(Some(keys)),
            state: Mutex::new(State::default()),
        });
        table.sessions.insert(session.id, Arc::clone(&session));
        session
    }

    fn remove(&self, id: u64) {
        self.table.lock().unwrap().sessions.remove(&id);
    }

    /// Ends every Session: `SIGHUP` to each process group, then `SIGKILL` to those still running
    /// after `END_WAIT`. Returns once each process has ended or been killed, as the end of the
    /// server needs it (API-server-relay-and-listen-ports §9).
    pub fn end_all(&self) {
        let sessions: Vec<Arc<Session>> = self
            .table
            .lock()
            .unwrap()
            .sessions
            .values()
            .cloned()
            .collect();
        for session in &sessions {
            if !session.has_exited() {
                let _ = rustix::process::kill_process_group(session.group, Signal::HUP);
            }
        }
        let deadline = Instant::now() + END_WAIT;
        while Instant::now() < deadline && sessions.iter().any(|s| !s.has_exited()) {
            std::thread::sleep(Duration::from_millis(20));
        }
        for session in sessions.iter().filter(|s| !s.has_exited()) {
            let _ = rustix::process::kill_process_group(session.group, Signal::KILL);
        }
    }
}

impl Session {
    pub(crate) fn is_terminal(&self) -> bool {
        matches!(self.kind, Kind::Terminal(_))
    }

    fn has_exited(&self) -> bool {
        self.state.lock().unwrap().exit.is_some()
    }

    /// Attaches the client whose output goes to `client`, and returns its token.
    ///
    /// The client receives the Session's id, then what the Session kept, then the output as it
    /// comes. An earlier client is told it was taken over. A terminal takes `size` where given,
    /// and its foreground process group gets `SIGWINCH` to redraw. An exited Session sends its
    /// exit, and is gone once the client says it received it
    /// (API-sessions-resume-where-stopped §3, §4, §6).
    ///
    /// A client that watches takes nothing over, and its input, resizes, and signals go nowhere.
    /// The `Notify` it gets back wakes when it fell behind and lost its attach.
    ///
    /// A client that received the output up to `after`, as one that reattaches, is sent the kept
    /// output without it. `identity` names the client, as the list shows its writer. A writer
    /// that `reclaim`s takes the Session only from no writer or one of its own identity, and is
    /// refused where another writes (API-sessions-resume-where-stopped §3, §4, §9).
    pub(crate) fn attach(
        self: &Arc<Self>,
        client: Client,
        size: Option<TerminalSize>,
        (watch, reclaim): (bool, bool),
        after: u64,
        identity: String,
    ) -> Result<(u64, Arc<tokio::sync::Notify>), Status> {
        let ended = Arc::new(tokio::sync::Notify::new());
        let token = {
            let mut state = self.state.lock().unwrap();
            state.next_token += 1;
            let token = state.next_token;
            let attached = Attached {
                token,
                client: client.clone(),
                identity,
                live: false,
                ended: Arc::clone(&ended),
            };
            if watch {
                state.watchers.push(attached);
            } else {
                if reclaim
                    && let Some(earlier) = &state.attached
                    && earlier.identity != attached.identity
                {
                    return Err(Status::failed_precondition(brood_proto::TAKEN));
                }
                if let Some(earlier) = state.attached.take() {
                    // The earlier client may lag behind; its notice waits for room off this lock.
                    tokio::spawn(async move { earlier.client.send(Message::TakenOver).await });
                }
                state.attached = Some(attached);
            }
            token
        };
        // The kept output may outnumber the room of the channel, so it goes out off the lock, in
        // rounds, until no newer output is left; the attach is live from then on.
        let session = Arc::clone(self);
        tokio::spawn(async move {
            client.send(Message::Session(session.id)).await;
            let mut sent = 0;
            // Where in all the output the client's bytes end: first where it said, or where the
            // kept output begins if that dropped more. The client hears of it first, and again
            // wherever the kept output dropped bytes before it sent them, so that its count of
            // the output stays true (API-sessions-resume-where-stopped §9).
            let mut told: Option<u64> = None;
            loop {
                let (chunks, start, exit, live) = {
                    let mut state = session.state.lock().unwrap();
                    if !state.is_client(token) {
                        return;
                    }
                    let first = state.written - state.kept_len as u64;
                    // Each newer chunk with where it starts in all the output, without the bytes
                    // before `after`, which the client has.
                    let mut at = first;
                    let mut chunks = Vec::new();
                    let mut start = None;
                    for (seq, chunk) in &state.kept {
                        let len = chunk.len() as u64;
                        if *seq > sent {
                            let skip = after.saturating_sub(at).min(len);
                            if skip < len {
                                let mut chunk = chunk.clone();
                                chunk.skip(skip as usize);
                                start.get_or_insert(at + skip);
                                chunks.push(chunk);
                            }
                            sent = *seq;
                        }
                        at += len;
                    }
                    // Without newer chunks, the client's bytes end where they ended.
                    let start = start
                        .or(told)
                        .unwrap_or_else(|| after.max(first).min(state.written));
                    // Live only once the client heard where its output stands: a chunk that
                    // came live before `from` would be counted twice.
                    let live = chunks.is_empty() && told == Some(start);
                    if live && let Some(attached) = state.client_mut(token) {
                        attached.live = true;
                    }
                    (chunks, start, state.exit, live)
                };
                if told != Some(start) {
                    client.send(Message::From(start)).await;
                }
                let length: u64 = chunks.iter().map(|c| c.len() as u64).sum();
                told = Some(start + length);
                if live {
                    if let Some(exit) = exit {
                        client.send(Message::Exit(exit)).await;
                    }
                    return;
                }
                for chunk in coalesce(chunks.into_iter()) {
                    client.send(Message::Chunk(chunk)).await;
                }
            }
        });
        if !watch
            && !self.has_exited()
            && let Kind::Terminal(master) = &self.kind
        {
            if let Some(size) = size {
                let _ = rustix::termios::tcsetwinsize(
                    master.as_fd(),
                    crate::terminal::winsize(Some(size)),
                );
            }
            self.redraw();
        }
        Ok((token, ended))
    }

    /// Asks the program in the foreground of the terminal to redraw its screen.
    fn redraw(&self) {
        if let Kind::Terminal(master) = &self.kind
            && let Ok(group) = rustix::termios::tcgetpgrp(master.as_fd())
        {
            let _ = rustix::process::kill_process_group(group, Signal::WINCH);
        }
    }

    /// Detaches the client of `token`, where it is still the one attached. Sends no signal.
    pub(crate) fn detach(&self, token: u64) {
        self.state.lock().unwrap().take(token);
    }

    /// Detaches the client of `token` on its request, once its earlier input went in, and
    /// answers it so (§8).
    pub(crate) async fn detach_on_request(&self, token: u64) {
        let client = { self.state.lock().unwrap().take(token).map(|a| a.client) };
        if let Some(client) = client {
            client.send(Message::Detached).await;
        }
    }

    fn is_attached(&self, token: u64) -> bool {
        self.state.lock().unwrap().is_attached(token)
    }

    /// Types `data`, where the client of `token` is still the one attached.
    pub(crate) fn type_keys(&self, token: u64, data: Vec<u8>) {
        if self.is_attached(token)
            && let Some(keys) = self.keys.lock().unwrap().as_ref()
        {
            let _ = keys.send(data);
        }
    }

    /// Closes the input of a process, where the client of `token` is still the one attached.
    pub(crate) fn close_input(&self, token: u64) {
        if self.is_attached(token) {
            self.keys.lock().unwrap().take();
        }
    }

    /// Sends `signal` to the process group, where the client of `token` is still attached and
    /// the process runs (§5).
    pub(crate) fn signal(&self, token: u64, signal: Signal) {
        if self.is_attached(token) && !self.has_exited() {
            let _ = rustix::process::kill_process_group(self.group, signal);
        }
    }

    /// Sends `signal` to the process group without an attach, where the process runs
    /// (API-sessions-resume-where-stopped §7). Returns whether it ran.
    pub(crate) fn kill(&self, signal: Signal) -> bool {
        if self.has_exited() {
            return false;
        }
        rustix::process::kill_process_group(self.group, signal).is_ok()
    }

    /// Resizes the terminal, where the client of `token` is still the one attached.
    pub(crate) fn resize(&self, token: u64, size: TerminalSize) {
        if self.is_attached(token)
            && let Kind::Terminal(master) = &self.kind
        {
            let _ =
                rustix::termios::tcsetwinsize(master.as_fd(), crate::terminal::winsize(Some(size)));
        }
    }

    /// Removes the Session once the client of `token` received its exit (§6).
    pub(crate) fn exit_received(&self, token: u64, sessions: &Sessions) {
        let received = {
            let state = self.state.lock().unwrap();
            state.exit.is_some() && state.is_client(token)
        };
        if received {
            sessions.remove(self.id);
        }
    }

    /// Keeps `chunk`, at most the last `KEPT` bytes of output, and sends it to the client
    /// attached. A client that reads slowly holds the reader back only while it is the one
    /// attached; a takeover frees the reader for the next.
    ///
    /// A watcher never holds the reader back: one whose channel is full loses its attach (§4).
    pub(crate) fn output(&self, chunk: Chunk) {
        let (attached, watchers) = {
            let mut state = self.state.lock().unwrap();
            keep(&mut state, chunk.clone());
            (state.live(), state.live_watchers())
        };
        for (token, client) in watchers {
            self.offer(token, &client, Message::Chunk(chunk.clone()));
        }
        if let Some((token, client)) = attached {
            self.deliver(token, &client, Message::Chunk(chunk));
        }
    }

    /// Sends `message` to the watcher of `token` where its channel has room, and takes its
    /// attach away where it has none.
    fn offer(&self, token: u64, client: &Client, message: Message) {
        if client.try_send(message).is_err()
            && let Some(watcher) = self.state.lock().unwrap().take(token)
        {
            watcher.ended.notify_one();
        }
    }

    /// Sends `message` to the client of `token` from a thread, waiting for room while it is
    /// still the one attached.
    fn deliver(&self, token: u64, client: &Client, mut message: Message) {
        loop {
            match client.try_send(message) {
                Ok(()) => return,
                Err(Unsent::Closed) => {
                    self.detach(token);
                    return;
                }
                Err(Unsent::Full(back)) => {
                    if !self.is_attached(token) {
                        return;
                    }
                    message = back;
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        }
    }

    /// Records how the process ended, and sends it to the client attached. The Session stays
    /// until a client says it received the exit (§6).
    pub(crate) fn exited(self: &Arc<Self>, exit: Exit) {
        let (attached, watchers) = {
            let mut state = self.state.lock().unwrap();
            state.exit = Some(exit);
            (state.live(), state.live_watchers())
        };
        // Every client attached receives the exit, a watcher behind too: its queue gets a while
        // to make room before it loses its attach. The watchers get it beside the writer, which
        // may stall (§6).
        let session = Arc::clone(self);
        let watching = std::thread::spawn(move || {
            for (token, client) in watchers {
                session.exit_to_watcher(token, &client, exit);
            }
        });
        if let Some((token, client)) = attached {
            self.deliver(token, &client, Message::Exit(exit));
        }
        let _ = watching.join();
    }

    /// Sends the exit to the watcher of `token`, waiting up to `EXIT_TO_WATCHER` for room, and
    /// takes its attach away where none came.
    fn exit_to_watcher(&self, token: u64, client: &Client, exit: Exit) {
        let deadline = std::time::Instant::now() + EXIT_TO_WATCHER;
        let mut message = Message::Exit(exit);
        loop {
            match client.try_send(message) {
                Ok(()) => return,
                Err(Unsent::Full(back)) if std::time::Instant::now() < deadline => {
                    message = back;
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => {
                    if let Some(watcher) = self.state.lock().unwrap().take(token) {
                        watcher.ended.notify_one();
                    }
                    return;
                }
            }
        }
    }
}

/// Joins neighbouring chunks of the same stream, so that the kept output goes out in few
/// messages.
fn coalesce(chunks: impl Iterator<Item = Chunk>) -> Vec<Chunk> {
    let mut joined: Vec<Chunk> = Vec::new();
    for chunk in chunks {
        match (joined.last_mut(), chunk) {
            (Some(Chunk::Terminal(into)), Chunk::Terminal(data))
            | (Some(Chunk::Stdout(into)), Chunk::Stdout(data))
            | (Some(Chunk::Stderr(into)), Chunk::Stderr(data)) => into.extend(data),
            (_, chunk) => joined.push(chunk),
        }
    }
    joined
}

/// Appends `chunk` to the kept output and drops the oldest bytes beyond `KEPT`.
fn keep(state: &mut State, mut chunk: Chunk) {
    let over = chunk.len().saturating_sub(KEPT);
    chunk.skip(over);
    state.seq += 1;
    state.written += chunk.len() as u64 + over as u64;
    state.kept_len += chunk.len();
    state.kept.push_back((state.seq, chunk));
    while state.kept_len > KEPT {
        let excess = state.kept_len - KEPT;
        let (_, front) = state.kept.front_mut().expect("kept output over the bound");
        if front.len() <= excess {
            state.kept_len -= front.len();
            state.kept.pop_front();
        } else {
            front.skip(excess);
            state.kept_len -= excess;
        }
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: API-sessions-resume-where-stopped
    use super::*;

    fn bytes(state: &State) -> Vec<u8> {
        state
            .kept
            .iter()
            .flat_map(|(_, c)| match c {
                Chunk::Terminal(d) | Chunk::Stdout(d) | Chunk::Stderr(d) => d.clone(),
            })
            .collect()
    }

    #[test]
    fn the_kept_output_is_the_last_mebibyte() {
        let mut state = State::default();
        keep(&mut state, Chunk::Terminal(vec![b'a'; KEPT - 10]));
        keep(&mut state, Chunk::Terminal(b"0123456789ABCDEF".to_vec()));
        let kept = bytes(&state);
        assert_eq!(kept.len(), KEPT);
        assert!(kept.ends_with(b"0123456789ABCDEF"));
        assert_eq!(kept[0], b'a');

        // A chunk larger than the bound leaves its own tail alone.
        let mut big: Vec<u8> = vec![b'x'; KEPT];
        big.extend_from_slice(b"end");
        keep(&mut state, Chunk::Terminal(big));
        let kept = bytes(&state);
        assert_eq!(kept.len(), KEPT);
        assert!(kept.ends_with(b"end"));
    }

    #[test]
    fn neighbouring_chunks_of_one_stream_go_out_as_one() {
        let joined = coalesce(
            [
                Chunk::Stdout(b"a".to_vec()),
                Chunk::Stdout(b"b".to_vec()),
                Chunk::Stderr(b"c".to_vec()),
                Chunk::Stdout(b"d".to_vec()),
            ]
            .into_iter(),
        );
        let shown: Vec<String> = joined
            .iter()
            .map(|c| match c {
                Chunk::Stdout(d) => format!("out:{}", String::from_utf8_lossy(d)),
                Chunk::Stderr(d) => format!("err:{}", String::from_utf8_lossy(d)),
                Chunk::Terminal(d) => format!("terminal:{}", String::from_utf8_lossy(d)),
            })
            .collect();
        assert_eq!(shown, ["out:ab", "err:c", "out:d"]);
    }

    #[test]
    fn standard_output_and_error_are_kept_apart_and_in_order() {
        let mut state = State::default();
        keep(&mut state, Chunk::Stdout(b"out".to_vec()));
        keep(&mut state, Chunk::Stderr(b"err".to_vec()));
        let kinds: Vec<&str> = state
            .kept
            .iter()
            .map(|(_, c)| match c {
                Chunk::Stdout(_) => "out",
                Chunk::Stderr(_) => "err",
                Chunk::Terminal(_) => "terminal",
            })
            .collect();
        assert_eq!(kinds, ["out", "err"]);
    }
}
