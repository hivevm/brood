//! The Sessions of a Brood Server: terminals that outlive the call that started them, which one
//! client at a time attaches to (API-sessions-outlive-their-client).

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::os::fd::AsFd;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use brood_proto::v1::terminal_output::Output;
use brood_proto::v1::{SessionInfo, TakenOver, TerminalExit, TerminalOutput, TerminalSize};
use tokio::sync::mpsc;
use tonic::Status;

/// How much output a Session keeps for the next attach (API-sessions-outlive-their-client §4).
pub const KEPT: usize = 1024 * 1024;

/// Where the output of a call goes.
type Sender = mpsc::Sender<Result<TerminalOutput, Status>>;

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

/// A terminal Session: a shell on a pseudo-terminal, its kept output, and the client attached.
pub(crate) struct Session {
    id: u64,
    command: Vec<String>,
    started: u64,
    master: File,
    keys: Mutex<std::sync::mpsc::Sender<Vec<u8>>>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    kept: VecDeque<u8>,
    attached: Option<(u64, Sender)>,
    next_token: u64,
    exit: Option<TerminalExit>,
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
                    kind: "terminal".into(),
                    command: session.command.clone(),
                    started: session.started,
                    attached: state.attached.is_some(),
                    exit: state.exit,
                }
            })
            .collect();
        list.sort_by_key(|info| info.id);
        list
    }

    pub(crate) fn get(&self, id: u64) -> Option<Arc<Session>> {
        self.table.lock().unwrap().sessions.get(&id).cloned()
    }

    /// Holds a new terminal Session, whose input goes to `keys`.
    pub(crate) fn insert(
        &self,
        master: File,
        keys: std::sync::mpsc::Sender<Vec<u8>>,
        command: Vec<String>,
    ) -> Arc<Session> {
        let mut table = self.table.lock().unwrap();
        table.next += 1;
        let session = Arc::new(Session {
            id: table.next,
            command,
            started: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            master,
            keys: Mutex::new(keys),
            state: Mutex::new(State::default()),
        });
        table.sessions.insert(session.id, Arc::clone(&session));
        session
    }

    fn remove(&self, id: u64) {
        self.table.lock().unwrap().sessions.remove(&id);
    }
}

impl Session {
    /// Attaches the client whose output goes to `output`, and returns its token.
    ///
    /// The client receives the Session's id, then what the Session kept, then the output as it
    /// comes. An earlier client is told it was taken over. A terminal takes `size` where given,
    /// and its foreground process group gets `SIGWINCH` to redraw. An exited Session sends its
    /// exit and is gone (API-sessions-outlive-their-client §3, §4, §6).
    pub(crate) fn attach(
        &self,
        output: Sender,
        size: Option<TerminalSize>,
        sessions: &Sessions,
    ) -> u64 {
        let mut state = self.state.lock().unwrap();
        if let Some((_, earlier)) = state.attached.take() {
            // The earlier client may lag behind; its notice waits for room off this lock.
            tokio::spawn(async move {
                let _ = earlier
                    .send(Ok(message(Output::TakenOver(TakenOver {}))))
                    .await;
            });
        }
        state.next_token += 1;
        let token = state.next_token;
        // A fresh channel has room for these three, so no send waits under the lock.
        let _ = output.try_send(Ok(message(Output::Session(self.id))));
        if !state.kept.is_empty() {
            let kept: Vec<u8> = state.kept.iter().copied().collect();
            let _ = output.try_send(Ok(message(Output::Data(kept))));
        }
        if let Some(exit) = state.exit {
            let _ = output.try_send(Ok(message(Output::Exit(exit))));
            drop(state);
            sessions.remove(self.id);
            return token;
        }
        state.attached = Some((token, output));
        drop(state);
        if let Some(size) = size {
            let _ = rustix::termios::tcsetwinsize(
                self.master.as_fd(),
                crate::terminal::winsize(Some(size)),
            );
        }
        self.redraw();
        token
    }

    /// Asks the program in the foreground of the terminal to redraw its screen.
    fn redraw(&self) {
        if let Ok(group) = rustix::termios::tcgetpgrp(self.master.as_fd()) {
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::WINCH);
        }
    }

    /// Detaches the client of `token`, where it is still the one attached. Sends no signal.
    pub(crate) fn detach(&self, token: u64) {
        let mut state = self.state.lock().unwrap();
        if state.attached.as_ref().is_some_and(|(t, _)| *t == token) {
            state.attached = None;
        }
    }

    fn is_attached(&self, token: u64) -> bool {
        let state = self.state.lock().unwrap();
        state.attached.as_ref().is_some_and(|(t, _)| *t == token)
    }

    /// Types `data`, where the client of `token` is still the one attached.
    pub(crate) fn type_keys(&self, token: u64, data: Vec<u8>) {
        if self.is_attached(token) {
            let _ = self.keys.lock().unwrap().send(data);
        }
    }

    /// Resizes the terminal, where the client of `token` is still the one attached.
    pub(crate) fn resize(&self, token: u64, size: TerminalSize) {
        if self.is_attached(token) {
            let _ = rustix::termios::tcsetwinsize(
                self.master.as_fd(),
                crate::terminal::winsize(Some(size)),
            );
        }
    }

    /// Keeps `data`, at most the last `KEPT` bytes, and sends it to the client attached.
    pub(crate) fn output(&self, data: &[u8]) {
        let attached = {
            let mut state = self.state.lock().unwrap();
            keep(&mut state.kept, data);
            state.attached.clone()
        };
        let Some((token, output)) = attached else {
            return;
        };
        // A client that reads slowly holds the reader back only while it is the one attached; a
        // takeover frees the reader for the next.
        let mut pending = Ok(message(Output::Data(data.to_vec())));
        loop {
            match output.try_send(pending) {
                Ok(()) => return,
                Err(mpsc::error::TrySendError::Closed(_)) => {
                    self.detach(token);
                    return;
                }
                Err(mpsc::error::TrySendError::Full(back)) => {
                    if !self.is_attached(token) {
                        return;
                    }
                    pending = back;
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        }
    }

    /// Records how the process ended. With a client attached, it receives the exit and the
    /// Session is gone; otherwise the Session keeps the exit for the next attach (§6).
    pub(crate) fn exited(&self, exit: TerminalExit, sessions: &Sessions) {
        let mut state = self.state.lock().unwrap();
        state.exit = Some(exit);
        if let Some((_, output)) = state.attached.take() {
            drop(state);
            let _ = output.blocking_send(Ok(message(Output::Exit(exit))));
            sessions.remove(self.id);
        }
    }
}

/// Appends `data` to `kept` and drops the oldest bytes beyond `KEPT`.
fn keep(kept: &mut VecDeque<u8>, data: &[u8]) {
    let data = &data[data.len().saturating_sub(KEPT)..];
    let over = (kept.len() + data.len()).saturating_sub(KEPT);
    kept.drain(..over);
    kept.extend(data);
}

fn message(output: Output) -> TerminalOutput {
    TerminalOutput {
        output: Some(output),
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: API-sessions-outlive-their-client
    use super::*;

    #[test]
    fn the_kept_output_is_the_last_mebibyte() {
        let mut kept = VecDeque::new();
        keep(&mut kept, &vec![b'a'; KEPT - 10]);
        keep(&mut kept, b"0123456789ABCDEF");
        assert_eq!(kept.len(), KEPT);
        let tail: Vec<u8> = kept.iter().rev().take(16).rev().copied().collect();
        assert_eq!(tail, b"0123456789ABCDEF");
        assert_eq!(kept[0], b'a');

        // A chunk larger than the bound leaves its own tail alone.
        let mut big: Vec<u8> = vec![b'x'; KEPT];
        big.extend_from_slice(b"end");
        keep(&mut kept, &big);
        assert_eq!(kept.len(), KEPT);
        let tail: Vec<u8> = kept.iter().rev().take(3).rev().copied().collect();
        assert_eq!(tail, b"end");
    }
}
