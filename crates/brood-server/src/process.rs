//! The processes service: a command without a terminal, its output streamed, its exit status
//! reported, and signals to its process group (G-7).
//!
//! As the terminal does, the command runs under `std::process` and its pipes are served by plain
//! threads, so the service needs no process driver of tokio. A command with `session` is a
//! Session (API-sessions-resume-where-stopped); one without is bound to its call.

use std::io::{ErrorKind, Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc as sync;
use std::time::Duration;

use brood_proto::v1::process_input::Input;
use brood_proto::v1::process_output::Output;
use brood_proto::v1::{ProcessExit, ProcessInput, ProcessOutput, ProcessStart};
use rustix::process::{Pid, Signal, kill_process_group};
use tokio::sync::mpsc;
use tonic::{Status, Streaming};

use crate::sessions::{Chunk, Client, Exit, FELL_BEHIND, Kind, Session, Sessions};

/// How long the exit of a command waits for more of its output once it ended, before it is sent
/// without it: a background job may hold the pipes open long after the command ended.
const DRAIN: Duration = Duration::from_millis(250);

/// The stream of a command's output, as the generated service returns it.
pub type RunStream = tokio_stream::wrappers::ReceiverStream<Result<ProcessOutput, Status>>;

/// What a reader of one pipe tells the thread that reports the exit.
#[derive(Debug)]
enum Pipe {
    /// It waits to hand a chunk on: the client reads slower than the command wrote, and the
    /// drain must not end while the chunk waits.
    Sending,
    /// It handed the chunk on.
    Sent,
    /// The pipe closed.
    Closed,
}

/// Starts the command of the client's first message and returns the stream of its output.
pub(crate) async fn run(
    mut input: Streaming<ProcessInput>,
    sessions: Arc<Sessions>,
) -> Result<RunStream, Status> {
    let (mut watch, mut reclaim) = (false, false);
    let mut after = 0;
    let identity;
    let session = match input.message().await? {
        Some(ProcessInput {
            input: Some(Input::Start(start)),
        }) if start.session => {
            identity = start.client.clone();
            start_session(&start, &sessions)?
        }
        Some(ProcessInput {
            input: Some(Input::Start(start)),
        }) => return bound(input, start),
        Some(ProcessInput {
            input: Some(Input::Attach(attach)),
        }) => {
            let id = attach.session;
            (watch, reclaim) = (attach.watch, attach.reclaim);
            after = attach.after;
            identity = attach.client;
            sessions
                .get(id)
                .filter(|session| !session.is_terminal())
                .ok_or_else(|| {
                    Status::not_found(format!("no process Session {id} in this server"))
                })?
        }
        _ => {
            return Err(Status::invalid_argument(
                "a process starts with `start` or `attach`",
            ));
        }
    };
    let (output, stream) = mpsc::channel(64);
    let (token, ended) = session.attach(
        Client::Process(output.clone()),
        None,
        (watch, reclaim),
        after,
        identity,
    )?;
    tokio::spawn(async move {
        loop {
            tokio::select! {
                message = input.message() => match message {
                    Ok(Some(ProcessInput { input: Some(Input::Stdin(data)) })) => {
                        session.type_keys(token, data);
                    }
                    Ok(Some(ProcessInput { input: Some(Input::CloseStdin(true)) })) => {
                        session.close_input(token);
                    }
                    Ok(Some(ProcessInput { input: Some(Input::Signal(number)) })) => {
                        if let Some(signal) = Signal::from_named_raw(number) {
                            session.signal(token, signal);
                        }
                    }
                    // Everything the client sent before went in by now (§8).
                    Ok(Some(ProcessInput { input: Some(Input::Detach(true)) })) => {
                        session.detach_on_request(token).await;
                        break;
                    }
                    // The call ends with the receipt, which tells the client it arrived.
                    Ok(Some(ProcessInput { input: Some(Input::ExitReceived(true)) })) => {
                        session.exit_received(token, &sessions);
                        break;
                    }
                    Ok(Some(_)) => {}
                    // The client sends no more; it stays attached while it reads.
                    Ok(None) => {
                        output.closed().await;
                        break;
                    }
                    Err(_) => break,
                },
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

/// Starts a command as a Session, with the threads that keep its output, feed its input, and
/// wait for its end.
fn start_session(start: &ProcessStart, sessions: &Arc<Sessions>) -> Result<Arc<Session>, Status> {
    let id = sessions.next_id();
    let mut child = spawn(start, Some(id))?;
    let group = Pid::from_child(&child);
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let stdin = child.stdin.take().expect("stdin is piped");
    let (typed, keys) = sync::channel::<Vec<u8>>();
    std::thread::spawn(move || feed(stdin, keys));
    let session = sessions.insert(id, Kind::Process, group, typed, start.argv.clone());
    let (pipes, piped) = sync::channel();
    for (pipe, wrap) in [
        (
            Box::new(stdout) as Box<dyn Read + Send>,
            Chunk::Stdout as fn(Vec<u8>) -> Chunk,
        ),
        (Box::new(stderr), Chunk::Stderr),
    ] {
        let (session, pipes) = (Arc::clone(&session), pipes.clone());
        std::thread::spawn(move || keep_output(pipe, wrap, &session, pipes));
    }
    drop(pipes);
    std::thread::spawn({
        let session = Arc::clone(&session);
        move || {
            let status = child.wait();
            drain(&piped, 2, DRAIN);
            session.exited(match status {
                Ok(status) => Exit {
                    code: status.code().unwrap_or(0),
                    signal: status.signal().unwrap_or(0),
                },
                Err(_) => Exit {
                    code: -1,
                    signal: 0,
                },
            });
        }
    });
    Ok(session)
}

/// Keeps what a pipe of a Session's command writes, until it closes.
fn keep_output(
    mut pipe: Box<dyn Read + Send>,
    wrap: fn(Vec<u8>) -> Chunk,
    session: &Session,
    pipes: sync::Sender<Pipe>,
) {
    let mut buffer = vec![0u8; 16 * 1024];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) => break,
            // The exit waits for a chunk that waits for a slow client, as `pump` has it, so that
            // no output comes after the exit.
            Ok(n) => {
                let _ = pipes.send(Pipe::Sending);
                session.output(wrap(buffer[..n].to_vec()));
                let _ = pipes.send(Pipe::Sent);
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    let _ = pipes.send(Pipe::Closed);
}

/// Runs a command bound to its call: a dropped call sends it `SIGHUP`, as Brood's own steps
/// after a start want it (API-sessions-resume-where-stopped §2).
fn bound(mut input: Streaming<ProcessInput>, start: ProcessStart) -> Result<RunStream, Status> {
    let mut child = spawn(&start, None)?;
    let group = Pid::from_child(&child);
    let (output, stream) = mpsc::channel(64);
    let (pipes, piped) = sync::channel();
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let stdin = child.stdin.take().expect("stdin is piped");
    for (pipe, wrap) in [
        (
            Box::new(stdout) as Box<dyn Read + Send>,
            Output::Stdout as fn(Vec<u8>) -> Output,
        ),
        (Box::new(stderr), Output::Stderr),
    ] {
        let (sender, pipes) = (output.clone(), pipes.clone());
        std::thread::spawn(move || pump(pipe, wrap, sender, pipes));
    }
    drop(pipes);
    let sender = output.clone();
    // Once the command is reaped its pid may name another process group, which no signal may
    // reach.
    let exited = Arc::new(AtomicBool::new(false));
    let reaped = exited.clone();
    std::thread::spawn(move || report_exit(child, piped, sender, reaped));

    let (typed, keys) = sync::channel::<Vec<u8>>();
    std::thread::spawn(move || feed(stdin, keys));
    tokio::spawn(async move {
        let mut typed = Some(typed);
        loop {
            tokio::select! {
                message = input.message() => match message {
                    Ok(Some(ProcessInput { input: Some(Input::Stdin(data)) })) => {
                        if typed.as_ref().is_some_and(|t| t.send(data).is_err()) {
                            typed = None;
                        }
                    }
                    Ok(Some(ProcessInput { input: Some(Input::CloseStdin(true)) })) => {
                        typed = None;
                    }
                    Ok(Some(ProcessInput { input: Some(Input::Signal(number)) })) => {
                        if let Some(signal) = Signal::from_named_raw(number)
                            && !exited.load(Ordering::SeqCst)
                        {
                            let _ = kill_process_group(group, signal);
                        }
                    }
                    Ok(Some(_)) => {}
                    // The client sends nothing more; the command runs on until it ends.
                    Ok(None) => {
                        drop(typed.take());
                        output.closed().await;
                        break;
                    }
                    Err(_) => break,
                },
                // Nobody reads the output any more.
                () = output.closed() => break,
            }
        }
        // The command leads its own process group, whose id is its pid. A background job may
        // outlive it in the group; the hangup reaches it while the command is not yet reaped.
        if !exited.load(Ordering::SeqCst) {
            let _ = kill_process_group(group, Signal::HUP);
        }
    });
    Ok(tokio_stream::wrappers::ReceiverStream::new(stream))
}

/// Starts the command in a process group of its own, with its three standard streams piped;
/// through the user's login shell where the client asks for it. A Session's knows its `id`.
fn spawn(start: &ProcessStart, id: Option<u64>) -> Result<Child, Status> {
    let Some((program, args)) = start.argv.split_first() else {
        return Err(Status::invalid_argument("`start` names no program"));
    };
    let mut command = if start.login_shell {
        let account = crate::terminal::Account::of_this_process();
        let shell = account.login_shell().ok_or_else(|| {
            Status::failed_precondition("the container has neither the user's shell nor /bin/sh")
        })?;
        let mut command = Command::new(shell);
        command
            .arg0(crate::terminal::login_name(shell))
            .arg("-c")
            .arg(crate::terminal::EXEC_COMMAND)
            .arg(program);
        command
    } else {
        Command::new(program)
    };
    command
        .args(args)
        .envs(&start.env)
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(id) = id {
        command.env(crate::SESSION_VARIABLE, id.to_string());
    }
    // SAFETY: the closure calls only `signal`, which is async-signal-safe, and allocates nothing.
    unsafe {
        command.pre_exec(|| {
            crate::terminal::default_signals();
            Ok(())
        });
    }
    if !start.cwd.is_empty() {
        command.current_dir(crate::files::checked(&start.cwd)?);
    }
    command.spawn().map_err(|e| match e.kind() {
        ErrorKind::NotFound => Status::not_found(format!(
            "{program}: no such program, or no such working directory"
        )),
        ErrorKind::PermissionDenied => Status::permission_denied(format!("{program}: {e}")),
        _ => Status::internal(format!("{program}: {e}")),
    })
}

/// Forwards one pipe until it closes or nobody reads, telling `pipes` of each chunk.
fn pump(
    mut pipe: Box<dyn Read + Send>,
    wrap: fn(Vec<u8>) -> Output,
    output: mpsc::Sender<Result<ProcessOutput, Status>>,
    pipes: sync::Sender<Pipe>,
) {
    let mut buffer = vec![0u8; 16 * 1024];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                let _ = pipes.send(Pipe::Sending);
                let sent = output.blocking_send(Ok(message(wrap(buffer[..n].to_vec()))));
                let _ = pipes.send(Pipe::Sent);
                if sent.is_err() {
                    break;
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    let _ = pipes.send(Pipe::Closed);
}

/// Waits for the command, then for the rest of its output, and sends how it ended.
fn report_exit(
    mut child: Child,
    pipes: sync::Receiver<Pipe>,
    output: mpsc::Sender<Result<ProcessOutput, Status>>,
    exited: Arc<AtomicBool>,
) {
    let status = child.wait();
    exited.store(true, Ordering::SeqCst);
    drain(&pipes, 2, DRAIN);
    let exit = match status {
        Ok(status) => ProcessExit {
            code: status.code().unwrap_or(0),
            signal: status.signal().unwrap_or(0),
        },
        Err(e) => {
            let _ = output.blocking_send(Err(Status::internal(e.to_string())));
            return;
        }
    };
    let _ = output.blocking_send(Ok(message(Output::Exit(exit))));
}

/// Waits until `open` pipes closed, or until `quiet` passes with no chunk read and none waiting
/// to be handed on. A chunk that waits for a slow client never times out, so no output comes
/// after the exit.
fn drain(pipes: &sync::Receiver<Pipe>, mut open: usize, quiet: Duration) {
    let mut sending = 0usize;
    while open > 0 {
        let next = if sending > 0 {
            pipes.recv().ok()
        } else {
            pipes.recv_timeout(quiet).ok()
        };
        match next {
            Some(Pipe::Sending) => sending += 1,
            Some(Pipe::Sent) => sending = sending.saturating_sub(1),
            Some(Pipe::Closed) => open -= 1,
            None => break,
        }
    }
}

/// Writes what the client sends to the command's standard input, on a thread of its own, so a
/// command that does not read blocks only this thread. The pipe closes when the client closes it.
fn feed(mut stdin: ChildStdin, keys: sync::Receiver<Vec<u8>>) {
    for data in keys {
        if stdin.write_all(&data).is_err() {
            break;
        }
    }
}

fn message(output: Output) -> ProcessOutput {
    ProcessOutput {
        output: Some(output),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[tokio::test]
    async fn the_exit_of_a_session_waits_for_a_chunk_a_slow_client_has_not_taken() {
        //! Verifies: API-sessions-resume-where-stopped
        let sessions = Arc::new(Sessions::default());
        let start = ProcessStart {
            argv: vec![
                "sh".into(),
                "-c".into(),
                "sleep 0.2; printf a; sleep 0.05; printf b".into(),
            ],
            session: true,
            ..Default::default()
        };
        let session = start_session(&start, &sessions).expect("a Session");
        // Room for the id and `a`; `b` waits for a client that does not read.
        let (output, mut read) = mpsc::channel(2);
        session
            .attach(
                Client::Process(output),
                None,
                (false, false),
                0,
                String::new(),
            )
            .unwrap();
        tokio::time::sleep(Duration::from_millis(900)).await;
        assert!(
            sessions.list()[0].exit.is_none(),
            "the exit came while `b` still waited"
        );
        let mut seen = Vec::new();
        while let Some(Ok(message)) = read.recv().await {
            let last = matches!(message.output, Some(Output::Exit(_)));
            seen.push(match message.output {
                Some(Output::Session(_)) => "id".to_string(),
                Some(Output::From(offset)) => format!("from {offset}"),
                Some(Output::Stdout(data)) => String::from_utf8_lossy(&data).into_owned(),
                Some(Output::Exit(_)) => "exit".to_string(),
                other => format!("{other:?}"),
            });
            if last {
                break;
            }
        }
        assert_eq!(seen, ["id", "from 0", "a", "b", "exit"]);
    }

    #[test]
    fn the_drain_waits_for_a_chunk_a_slow_client_has_not_taken() {
        let (pipes, piped) = sync::channel();
        pipes.send(Pipe::Sending).unwrap();
        // Taken before the thread starts, so that its pause lies within the time measured.
        let started = Instant::now();
        std::thread::spawn(move || {
            // The client takes the chunk only after several drains passed.
            std::thread::sleep(Duration::from_millis(200));
            pipes.send(Pipe::Sent).unwrap();
            pipes.send(Pipe::Closed).unwrap();
            pipes.send(Pipe::Closed).unwrap();
        });
        drain(&piped, 2, Duration::from_millis(20));
        assert!(started.elapsed() >= Duration::from_millis(200));
    }

    #[test]
    fn the_drain_ends_after_quiet_when_a_pipe_stays_open() {
        let (pipes, piped) = sync::channel::<Pipe>();
        let started = Instant::now();
        drain(&piped, 2, Duration::from_millis(20));
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(pipes);
    }
}
