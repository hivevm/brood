//! The processes service: a command without a terminal, its output streamed, its exit status
//! reported, and signals to its process group (G-7).
//!
//! As the terminal does, the command runs under `std::process` and its pipes are served by plain
//! threads, so the server needs neither tokio's process driver nor its signal driver
//! (API-grpc-over-exec-tunnel §2).

use std::io::{ErrorKind, Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc as sync;
use std::time::Duration;

use brood_proto::v1::process_input::Input;
use brood_proto::v1::process_output::Output;
use brood_proto::v1::{ProcessExit, ProcessInput, ProcessOutput, ProcessStart};
use rustix::process::{Pid, Signal, kill_process_group};
use tokio::sync::mpsc;
use tonic::{Status, Streaming};

/// How long the exit of a command waits for more of its output once it ended, before it is sent
/// without it: a background job may hold the pipes open long after the command ended.
const DRAIN: Duration = Duration::from_millis(250);

/// The stream of a command's output, as the generated service returns it.
pub type RunStream = tokio_stream::wrappers::ReceiverStream<Result<ProcessOutput, Status>>;

/// What a reader of one pipe tells the thread that reports the exit.
enum Pipe {
    /// It forwarded a chunk: more may follow.
    Read,
    /// The pipe closed.
    Closed,
}

/// Starts the command of the client's first message and returns the stream of its output.
pub(crate) async fn run(mut input: Streaming<ProcessInput>) -> Result<RunStream, Status> {
    let start = match input.message().await? {
        Some(ProcessInput {
            input: Some(Input::Start(start)),
        }) => start,
        _ => return Err(Status::invalid_argument("a process starts with `start`")),
    };
    let mut child = spawn(&start)?;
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
    std::thread::spawn(move || report_exit(child, piped, sender));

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
                        if let Some(signal) = Signal::from_named_raw(number) {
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
        // The command leads its own process group, whose id is its pid. After its exit the
        // group may be gone, and the signal reaches nobody.
        let _ = kill_process_group(group, Signal::HUP);
    });
    Ok(tokio_stream::wrappers::ReceiverStream::new(stream))
}

/// Starts the command in a process group of its own, with its three standard streams piped.
fn spawn(start: &ProcessStart) -> Result<Child, Status> {
    let Some((program, args)) = start.argv.split_first() else {
        return Err(Status::invalid_argument("`start` names no program"));
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .envs(&start.env)
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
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
                if output
                    .blocking_send(Ok(message(wrap(buffer[..n].to_vec()))))
                    .is_err()
                {
                    break;
                }
                let _ = pipes.send(Pipe::Read);
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    let _ = pipes.send(Pipe::Closed);
}

/// Waits for the command, then for the rest of its output while it keeps coming, and sends how
/// it ended. The output stops counting once both pipes closed, or once `DRAIN` passes with
/// nothing read.
fn report_exit(
    mut child: Child,
    pipes: sync::Receiver<Pipe>,
    output: mpsc::Sender<Result<ProcessOutput, Status>>,
) {
    let status = child.wait();
    let mut open = 2;
    while open > 0 {
        match pipes.recv_timeout(DRAIN) {
            Ok(Pipe::Read) => {}
            Ok(Pipe::Closed) => open -= 1,
            Err(_) => break,
        }
    }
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
