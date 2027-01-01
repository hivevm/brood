//! The client of the Brood Server: gRPC over one HTTP/2 connection on an Exec Tunnel, opened by
//! the Handshake (API-server-relay-and-listen-ports §7, §8).

pub mod claude;
pub mod forward;

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

pub use brood_proto::PROTOCOL_VERSION;
use brood_proto::v1::brood_client::BroodClient;
use brood_proto::v1::dir_entry::Kind;
use brood_proto::v1::process_input::Input as ProcessIn;
use brood_proto::v1::process_output::Output as ProcessOut;
use brood_proto::v1::terminal_input::Input;
use brood_proto::v1::terminal_output::Output;
use brood_proto::v1::write_file_input::Input as WriteIn;
use brood_proto::v1::{
    FileChunk, HelloReply, HelloRequest, KillSessionRequest, ListDirRequest, ListSessionsRequest,
    PingRequest, ProcessAttach, ProcessInput, ProcessOutput, ProcessStart, ReadFileRequest,
    TerminalAttach, TerminalInput, TerminalOpen, TerminalOutput, TerminalSize, WriteFileInput,
    WriteFileOpen,
};
use hyper::body::Incoming;
use hyper::client::conn::http2::SendRequest;
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;

/// The version of this client, which is the version of the Brood Server it places.
pub const CLIENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A connection to a Brood Server whose Handshake succeeded.
pub struct Connection {
    client: BroodClient<Http2>,
    hello: HelloReply,
    /// The identity this client names when it writes to a Session
    /// (API-sessions-resume-where-stopped §3).
    identity: String,
}

/// An identity of a client that no other client is likely to have: this process and the time.
/// It tells a client's own attaches apart, and guards nothing.
pub fn new_identity() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{:x}-{nanos:x}", std::process::id())
}

/// Why a connection could not be opened or a call failed.
#[derive(Debug)]
pub enum ClientError {
    /// The HTTP/2 connection over the Exec Tunnel failed.
    Transport(hyper::Error),
    /// The Brood Server answered a call with an error.
    Call(tonic::Status),
    /// The Handshake found another protocol version on the running server, which holds
    /// `sessions` Sessions.
    ProtocolMismatch {
        client: u32,
        server: u32,
        server_version: String,
        sessions: u32,
    },
    /// The stream of a call ended before the client was done with it.
    Closed,
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "the connection to the Brood Server failed: {e}"),
            Self::Call(s) => write!(f, "the Brood Server refused the call: {}", s.message()),
            Self::ProtocolMismatch {
                client,
                server,
                server_version,
                sessions,
            } => write!(
                f,
                "protocol version mismatch: this brood speaks protocol {client}, the running \
                 Brood Server {server_version} speaks protocol {server} and holds {sessions} \
                 Session(s); `brood restart-server` ends them and starts the Brood Server of \
                 this brood"
            ),
            Self::Closed => write!(f, "the Brood Server closed the stream"),
        }
    }
}

impl std::error::Error for ClientError {}

impl ClientError {
    /// Whether the server answered that it holds no such thing, as a Session that is gone.
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::Call(status) if status.code() == tonic::Code::NotFound)
    }

    /// Whether the server ended the call of a watcher that fell behind the Session's output
    /// (API-sessions-resume-where-stopped §4).
    pub fn fell_behind(&self) -> bool {
        matches!(self, Self::Call(status) if status.code() == tonic::Code::ResourceExhausted)
    }

    /// Whether the server refused a reattach because a client of another identity writes to the
    /// Session (API-sessions-resume-where-stopped §9).
    pub fn is_taken(&self) -> bool {
        matches!(self, Self::Call(status)
            if status.code() == tonic::Code::FailedPrecondition
                && status.message() == brood_proto::TAKEN)
    }
}

impl Connection {
    /// Opens a connection over `io` and runs the Handshake. On a protocol mismatch it closes the
    /// tunnel before any other call and returns `ClientError::ProtocolMismatch`.
    pub async fn connect<IO>(io: IO) -> Result<Self, ClientError>
    where
        IO: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let (send, connection) =
            hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(io))
                .await
                .map_err(ClientError::Transport)?;
        tokio::spawn(connection);
        let origin = http::Uri::from_static("http://brood-server");
        let mut client = BroodClient::with_origin(Http2(send), origin);
        let hello = client
            .hello(HelloRequest {
                protocol_version: PROTOCOL_VERSION,
                client_version: CLIENT_VERSION.to_string(),
            })
            .await
            .map_err(ClientError::Call)?
            .into_inner();
        if hello.protocol_version != PROTOCOL_VERSION {
            return Err(ClientError::ProtocolMismatch {
                client: PROTOCOL_VERSION,
                server: hello.protocol_version,
                server_version: hello.server_version,
                sessions: hello.sessions,
            });
        }
        Ok(Self {
            client,
            hello,
            identity: new_identity(),
        })
    }

    /// A second handle on the same connection, for a call that runs beside the others, such as a
    /// forwarded connection.
    pub fn clone_handle(&self) -> Connection {
        Connection {
            client: self.client.clone(),
            hello: self.hello.clone(),
            identity: self.identity.clone(),
        }
    }

    /// The identity this client names when it writes to a Session, one of its own by default.
    pub fn identity(&self) -> &str {
        &self.identity
    }

    /// Names this client by `identity`, as `brood` does with one identity per run, so that a
    /// reattach over a new connection takes back its own attach
    /// (API-sessions-resume-where-stopped §9).
    pub fn set_identity(&mut self, identity: impl Into<String>) {
        self.identity = identity.into();
    }

    /// What the server reported in the Handshake.
    pub fn hello(&self) -> &HelloReply {
        &self.hello
    }

    /// One round trip; returns the sequence number the server echoed.
    pub async fn ping(&mut self, sequence: u64) -> Result<u64, ClientError> {
        let reply = self
            .client
            .ping(PingRequest { sequence })
            .await
            .map_err(ClientError::Call)?;
        Ok(reply.into_inner().sequence)
    }

    /// Opens an interactive terminal: the user's login shell in the container, on a
    /// pseudo-terminal of `size` whose `$TERM` is `term`, or the server's default where it is
    /// empty.
    pub async fn terminal(&mut self, term: &str, size: Size) -> Result<Terminal, ClientError> {
        self.terminal_running(term, size, &[], "").await
    }

    /// Opens a terminal as [`Connection::terminal`] does, in which the login shell runs `command`
    /// in `cwd` instead of an interactive shell. An empty `command` is the interactive shell,
    /// an empty `cwd` the user's home. A program the shell does not find ends with status 127.
    pub async fn terminal_running(
        &mut self,
        term: &str,
        size: Size,
        command: &[String],
        cwd: &str,
    ) -> Result<Terminal, ClientError> {
        let (input, typed) = mpsc::channel(64);
        let open = Input::Open(TerminalOpen {
            term: term.to_string(),
            size: Some(size.into()),
            command: command.to_vec(),
            cwd: cwd.to_string(),
            client: self.identity.clone(),
        });
        self.terminal_call(input, typed, open).await
    }

    /// Attaches to the Session `id` with the local terminal's `size`: its kept output comes
    /// first, then its output as it comes (API-sessions-resume-where-stopped §3, §4).
    pub async fn attach(&mut self, id: u64, size: Size) -> Result<Terminal, ClientError> {
        self.attach_terminal(id, size, (false, false), 0).await
    }

    /// Watches the terminal Session `id`: its output as an attach receives it, without input,
    /// resize, or takeover (API-sessions-resume-where-stopped §3). A watcher that falls behind
    /// loses its attach, and its stream ends.
    pub async fn watch(&mut self, id: u64, size: Size) -> Result<Terminal, ClientError> {
        self.attach_terminal(id, size, (true, false), 0).await
    }

    /// Attaches to the terminal Session `id` again, to write or to watch, as a client whose
    /// tunnel broke does: the kept output comes without the first `after` bytes, which the client
    /// received before ([`Terminal::received`]). A writer takes back only an attach of its own
    /// identity: where another client writes, the server refuses it, which
    /// [`ClientError::is_taken`] tells (API-sessions-resume-where-stopped §9).
    pub async fn reattach(
        &mut self,
        id: u64,
        size: Size,
        watch: bool,
        after: u64,
    ) -> Result<Terminal, ClientError> {
        self.attach_terminal(id, size, (watch, !watch), after).await
    }

    async fn attach_terminal(
        &mut self,
        id: u64,
        size: Size,
        (watch, reclaim): (bool, bool),
        after: u64,
    ) -> Result<Terminal, ClientError> {
        let (input, typed) = mpsc::channel(64);
        let attach = Input::Attach(TerminalAttach {
            session: id,
            size: Some(size.into()),
            watch,
            after,
            client: self.identity.clone(),
            reclaim,
        });
        self.terminal_call(input, typed, attach).await
    }

    /// Starts the call `Terminal` with `first`, and reads the Session's id the server answers.
    async fn terminal_call(
        &mut self,
        input: mpsc::Sender<TerminalInput>,
        typed: mpsc::Receiver<TerminalInput>,
        first: Input,
    ) -> Result<Terminal, ClientError> {
        let keys = Keys(input);
        keys.send(first).await?;
        let mut output = self
            .client
            .terminal(tokio_stream::wrappers::ReceiverStream::new(typed))
            .await
            .map_err(ClientError::Call)?
            .into_inner();
        let id = match output.message().await.map_err(ClientError::Call)? {
            Some(TerminalOutput {
                output: Some(Output::Session(id)),
            }) => id,
            _ => return Err(ClientError::Closed),
        };
        Ok(Terminal {
            id,
            keys,
            output,
            exit: None,
            received: 0,
        })
    }

    /// Sends the signal `number` to the process group of the Session `id`, without an attach;
    /// 0 is SIGTERM (API-sessions-resume-where-stopped §7).
    pub async fn kill(&mut self, id: u64, number: i32) -> Result<(), ClientError> {
        self.client
            .kill_session(KillSessionRequest {
                session: id,
                signal: number,
            })
            .await
            .map_err(ClientError::Call)?;
        Ok(())
    }

    /// The Sessions of the server, by id.
    pub async fn sessions(&mut self) -> Result<Vec<SessionInfo>, ClientError> {
        let reply = self
            .client
            .list_sessions(ListSessionsRequest {})
            .await
            .map_err(ClientError::Call)?;
        Ok(reply
            .into_inner()
            .sessions
            .into_iter()
            .map(|info| SessionInfo {
                id: info.id,
                kind: info.kind,
                command: info.command,
                started: info.started,
                attached: info.attached,
                watchers: info.watchers,
                writer: info.writer,
                exit: info.exit.map(|exit| ExitStatus {
                    code: exit.code,
                    signal: exit.signal,
                }),
            })
            .collect())
    }
}

/// How long a Brood Server may take to be reached and to name its Sessions before it counts as one
/// that does not answer.
pub const LIST_WAIT: Duration = Duration::from_secs(10);

/// The Sessions that run, those with no exit, on the server `open` connects to; otherwise why they
/// cannot be listed. A server that hangs takes the connection and never answers, so this waits
/// at most `LIST_WAIT`.
pub async fn running_sessions<E: fmt::Display>(
    open: impl Future<Output = Result<Connection, E>>,
) -> Result<Vec<SessionInfo>, String> {
    let listed = async {
        let mut connection = open.await.map_err(|e| e.to_string())?;
        connection.sessions().await.map_err(|e| e.to_string())
    };
    let mut sessions = tokio::time::timeout(LIST_WAIT, listed)
        .await
        .unwrap_or_else(|_| {
            Err(format!(
                "its Brood Server was not reached or did not answer within {} seconds",
                LIST_WAIT.as_secs_f32()
            ))
        })?;
    sessions.retain(|info| info.exit.is_none());
    Ok(sessions)
}

/// What `chunks` hold, or `None` once that is more than `max` bytes.
async fn up_to(
    max: usize,
    chunks: Result<tonic::Response<tonic::Streaming<FileChunk>>, tonic::Status>,
) -> Result<Option<Vec<u8>>, ClientError> {
    let mut chunks = chunks.map_err(ClientError::Call)?.into_inner();
    let mut content = Vec::new();
    while let Some(chunk) = chunks.message().await.map_err(ClientError::Call)? {
        if content.len() + chunk.data.len() > max {
            // Dropping the stream cancels the call on the server.
            return Ok(None);
        }
        content.extend_from_slice(&chunk.data);
    }
    Ok(Some(content))
}

impl Connection {
    /// The content of the file at `path`, an absolute path in the container.
    pub async fn read_file(&mut self, path: &str) -> Result<Vec<u8>, ClientError> {
        let mut chunks = self
            .client
            .read_file(ReadFileRequest {
                path: path.to_string(),
            })
            .await
            .map_err(ClientError::Call)?
            .into_inner();
        let mut content = Vec::new();
        while let Some(chunk) = chunks.message().await.map_err(ClientError::Call)? {
            content.extend_from_slice(&chunk.data);
        }
        Ok(content)
    }

    /// The content of the file at `path`, as `read_file` reads it, or `None` once more than `max`
    /// bytes have arrived: the rest is never read, so a file without end costs no memory.
    pub async fn read_file_up_to(
        &mut self,
        path: &str,
        max: usize,
    ) -> Result<Option<Vec<u8>>, ClientError> {
        let request = ReadFileRequest { path: path.into() };
        up_to(max, self.client.read_file(request).await).await
    }

    /// `read_file_up_to` for a file that is shown to a person: the server refuses the file of a
    /// login, by whatever path or link it is named (SEC-logins-host-or-none-chosen §10).
    pub async fn show_file_up_to(
        &mut self,
        path: &str,
        max: usize,
    ) -> Result<Option<Vec<u8>>, ClientError> {
        let request = ReadFileRequest { path: path.into() };
        up_to(max, self.client.show_file(request).await).await
    }

    /// Writes `content` to the file at `path`, creating or truncating it. `mode` gives the
    /// permission bits of a new file, 0 for 0644; `create_parents` creates the missing
    /// directories above it. Returns the bytes written.
    pub async fn write_file(
        &mut self,
        path: &str,
        content: &[u8],
        mode: u32,
        create_parents: bool,
    ) -> Result<u64, ClientError> {
        let open = WriteIn::Open(WriteFileOpen {
            path: path.to_string(),
            mode,
            create_parents,
        });
        let messages = std::iter::once(open)
            .chain(content.chunks(64 * 1024).map(|c| WriteIn::Data(c.to_vec())))
            .map(|input| WriteFileInput { input: Some(input) })
            .collect::<Vec<_>>();
        let reply = self
            .client
            .write_file(tokio_stream::iter(messages))
            .await
            .map_err(ClientError::Call)?;
        Ok(reply.into_inner().written)
    }

    /// Writes what `file` holds from its position on to the file at `path`, as
    /// [`Connection::write_file`] does, without holding it whole in memory.
    pub async fn write_file_from(
        &mut self,
        path: &str,
        mut file: std::fs::File,
        mode: u32,
    ) -> Result<u64, ClientError> {
        let (pieces, messages) = tokio::sync::mpsc::channel(16);
        let open = WriteIn::Open(WriteFileOpen {
            path: path.to_string(),
            mode,
            create_parents: false,
        });
        let reading = tokio::task::spawn_blocking(move || {
            let send = |input| {
                let message = WriteFileInput { input: Some(input) };
                // A call that ended early says why itself.
                pieces.blocking_send(message).is_ok()
            };
            let mut more = send(open);
            while more {
                let mut piece = vec![0; 64 * 1024];
                let read = std::io::Read::read(&mut file, &mut piece)?;
                piece.truncate(read);
                more = read > 0 && send(WriteIn::Data(piece));
            }
            Ok::<(), std::io::Error>(())
        });
        let messages = tokio_stream::wrappers::ReceiverStream::new(messages);
        let reply = self
            .client
            .write_file(messages)
            .await
            .map_err(ClientError::Call)?;
        reading
            .await
            .unwrap_or_else(|e| Err(std::io::Error::other(e)))
            .map_err(|e| ClientError::Call(tonic::Status::internal(format!("read: {e}"))))?;
        Ok(reply.into_inner().written)
    }

    /// The entries of the directory at `path`, sorted by name.
    pub async fn list_dir(&mut self, path: &str) -> Result<Vec<DirEntry>, ClientError> {
        let reply = self
            .client
            .list_dir(ListDirRequest {
                path: path.to_string(),
            })
            .await
            .map_err(ClientError::Call)?;
        Ok(reply
            .into_inner()
            .entries
            .into_iter()
            .map(|e| DirEntry {
                kind: match e.kind() {
                    Kind::File => EntryKind::File,
                    Kind::Directory => EntryKind::Directory,
                    Kind::Symlink => EntryKind::Symlink,
                    Kind::Other | Kind::Unspecified => EntryKind::Other,
                },
                name: e.name,
                size: e.size,
                mode: e.mode,
                modified: e.modified,
            })
            .collect())
    }

    /// Starts `argv` in the container without a terminal, with `env` on top of the server's
    /// environment, in `cwd` or the server's directory where it is empty.
    pub async fn run(
        &mut self,
        argv: &[String],
        env: &[(String, String)],
        cwd: &str,
    ) -> Result<Process, ClientError> {
        self.start(argv, env, cwd, false, false).await
    }

    /// Starts `argv` as [`Connection::run`] does, through the user's login shell, so that it is
    /// looked up in the PATH a login sets. A program the shell does not find ends with status
    /// 127 instead of a refused call.
    pub async fn run_in_login_shell(
        &mut self,
        argv: &[String],
        env: &[(String, String)],
        cwd: &str,
    ) -> Result<Process, ClientError> {
        self.start(argv, env, cwd, true, false).await
    }

    /// Starts `argv` as a process Session, through the user's login shell where `login_shell`
    /// asks for it. The Session outlives this call, and [`Connection::attach_process`] attaches
    /// to it again (API-sessions-resume-where-stopped §1).
    pub async fn run_session(
        &mut self,
        argv: &[String],
        env: &[(String, String)],
        cwd: &str,
        login_shell: bool,
    ) -> Result<Process, ClientError> {
        self.start(argv, env, cwd, login_shell, true).await
    }

    /// Attaches to the process Session `id`: its kept output first, then its output as it comes.
    pub async fn attach_process(&mut self, id: u64) -> Result<Process, ClientError> {
        self.attach_to_process(id, (false, false), 0).await
    }

    /// Watches the process Session `id`, as [`Connection::watch`] watches a terminal. An exit it
    /// reads is confirmed, so that the Brood Server lets the Session go
    /// (API-sessions-resume-where-stopped §6).
    pub async fn watch_process(&mut self, id: u64) -> Result<Process, ClientError> {
        self.attach_to_process(id, (true, false), 0).await
    }

    /// Watches the process Session `id` as [`Connection::watch_process`] does, but leaves its
    /// exit to the Session's clients from the start: it confirms none, so that the Session stays
    /// listed with its output (API-chat-holds-one-restartable-claude §4).
    pub async fn observe_process(&mut self, id: u64) -> Result<Process, ClientError> {
        let mut process = self.watch_process(id).await?;
        process.leaves_exit = true;
        Ok(process)
    }

    /// Attaches to the process Session `id` again, as [`Connection::reattach`] does to a
    /// terminal: `after` counts the bytes of standard output and error received before.
    pub async fn reattach_process(
        &mut self,
        id: u64,
        watch: bool,
        after: u64,
    ) -> Result<Process, ClientError> {
        self.attach_to_process(id, (watch, !watch), after).await
    }

    async fn attach_to_process(
        &mut self,
        id: u64,
        (watch, reclaim): (bool, bool),
        after: u64,
    ) -> Result<Process, ClientError> {
        let (input, sent) = mpsc::channel(64);
        let control = Control(input);
        control
            .send(ProcessIn::Attach(ProcessAttach {
                session: id,
                watch,
                after,
                client: self.identity.clone(),
                reclaim,
            }))
            .await?;
        self.process_call(control, sent, true).await
    }

    async fn start(
        &mut self,
        argv: &[String],
        env: &[(String, String)],
        cwd: &str,
        login_shell: bool,
        session: bool,
    ) -> Result<Process, ClientError> {
        let (input, sent) = mpsc::channel(64);
        let control = Control(input);
        control
            .send(ProcessIn::Start(ProcessStart {
                argv: argv.to_vec(),
                env: env.iter().cloned().collect(),
                cwd: cwd.to_string(),
                login_shell,
                session,
                client: self.identity.clone(),
            }))
            .await?;
        self.process_call(control, sent, session).await
    }

    /// Starts the call `Run` with what `control` sent, and reads the Session's id first where
    /// the call is one.
    async fn process_call(
        &mut self,
        control: Control,
        sent: mpsc::Receiver<ProcessInput>,
        session: bool,
    ) -> Result<Process, ClientError> {
        let mut output = self
            .client
            .run(tokio_stream::wrappers::ReceiverStream::new(sent))
            .await
            .map_err(ClientError::Call)?
            .into_inner();
        let id = if session {
            match output.message().await.map_err(ClientError::Call)? {
                Some(ProcessOutput {
                    output: Some(ProcessOut::Session(id)),
                }) => Some(id),
                _ => return Err(ClientError::Closed),
            }
        } else {
            None
        };
        Ok(Process {
            id,
            control,
            output,
            exit: None,
            received: 0,
            leaves_exit: false,
        })
    }
}

/// An entry of a directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub kind: EntryKind,
    pub size: u64,
    /// The permission bits.
    pub mode: u32,
    /// Seconds since the Unix epoch.
    pub modified: i64,
}

/// What an entry of a directory is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
    /// A symbolic link, not followed.
    Symlink,
    Other,
}

/// A running command: its control, which may be cloned and used from several tasks, and its
/// output.
pub struct Process {
    /// The id of the Session, where the command is one.
    id: Option<u64>,
    control: Control,
    output: tonic::Streaming<ProcessOutput>,
    /// An exit received whose receipt was still going out when a caller stopped waiting.
    exit: Option<ExitStatus>,
    /// Where in all the Session's output the output received ends, as a reattach names it.
    received: u64,
    /// Whether an exit received stays for another client, as [`Connection::observe_process`]
    /// watches.
    leaves_exit: bool,
}

/// How long a detach waits for the server to say that everything sent before went in.
const DETACH_WAIT: Duration = Duration::from_secs(2);

/// The sending side of a command: its standard input and its signals.
#[derive(Clone)]
pub struct Control(mpsc::Sender<ProcessInput>);

/// What a command shows next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProcessEvent {
    Stdout(Vec<u8>),
    Stderr(Vec<u8>),
    /// The command ended; the last event of a command.
    Exit(ExitStatus),
    /// Another client attached to the Session; the last event of this attach.
    TakenOver,
}

impl Control {
    async fn send(&self, input: ProcessIn) -> Result<(), ClientError> {
        self.0
            .send(ProcessInput { input: Some(input) })
            .await
            .map_err(|_| ClientError::Closed)
    }

    /// Writes `data` to the command's standard input.
    pub async fn write(&self, data: &[u8]) -> Result<(), ClientError> {
        self.send(ProcessIn::Stdin(data.to_vec())).await
    }

    /// Closes the command's standard input.
    pub async fn close_stdin(&self) -> Result<(), ClientError> {
        self.send(ProcessIn::CloseStdin(true)).await
    }

    /// Sends the signal `number` to the command's process group.
    pub async fn signal(&self, number: i32) -> Result<(), ClientError> {
        self.send(ProcessIn::Signal(number)).await
    }
}

impl Process {
    /// The id of the Session, where the command is one.
    pub fn id(&self) -> Option<u64> {
        self.id
    }

    /// Where in all the Session's standard output and error the output received ends, which a
    /// reattach names.
    pub fn received(&self) -> u64 {
        self.received
    }

    /// The control of the command.
    pub fn control(&self) -> Control {
        self.control.clone()
    }

    /// The next event, or `None` once the stream ended without one. An exit of a Session is
    /// confirmed to the server, which lets the Session go then
    /// (API-sessions-resume-where-stopped §6), but where [`Connection::observe_process`] watches.
    ///
    /// It is cancel safe: an exit whose receipt a caller stopped waiting for comes from the next
    /// call.
    pub async fn next(&mut self) -> Result<Option<ProcessEvent>, ClientError> {
        if let Some(status) = self.exit {
            if self.id.is_some() && !self.leaves_exit {
                self.confirm_exit().await;
            }
            self.exit = None;
            return Ok(Some(ProcessEvent::Exit(status)));
        }
        loop {
            let Some(message) = self.output.message().await.map_err(ClientError::Call)? else {
                return Ok(None);
            };
            match message.output {
                Some(ProcessOut::Stdout(data)) => {
                    self.received += data.len() as u64;
                    return Ok(Some(ProcessEvent::Stdout(data)));
                }
                Some(ProcessOut::Stderr(data)) => {
                    self.received += data.len() as u64;
                    return Ok(Some(ProcessEvent::Stderr(data)));
                }
                Some(ProcessOut::Exit(exit)) => {
                    let status = ExitStatus {
                        code: exit.code,
                        signal: exit.signal,
                    };
                    self.exit = Some(status);
                    if self.id.is_some() && !self.leaves_exit {
                        self.confirm_exit().await;
                    }
                    self.exit = None;
                    return Ok(Some(ProcessEvent::Exit(status)));
                }
                Some(ProcessOut::TakenOver(_)) => return Ok(Some(ProcessEvent::TakenOver)),
                // Where the output that follows starts, as a reattach names it.
                Some(ProcessOut::From(offset)) => self.received = offset,
                Some(ProcessOut::Session(_) | ProcessOut::Detached(_)) | None => continue,
            }
        }
    }

    /// Tells the server the exit arrived, and waits up to two seconds for it to end the call,
    /// which says the receipt went in: a connection dropped at once could lose it (§6).
    async fn confirm_exit(&mut self) {
        if self
            .control
            .send(ProcessIn::ExitReceived(true))
            .await
            .is_ok()
        {
            let _ = tokio::time::timeout(DETACH_WAIT, async {
                while let Ok(Some(_)) = self.output.message().await {}
            })
            .await;
        }
    }

    /// Detaches from the Session once everything sent before reached it, and waits up to two
    /// seconds for the server to say so (§8). The command runs on.
    pub async fn detach(mut self) {
        if self.control.send(ProcessIn::Detach(true)).await.is_err() {
            return;
        }
        let _ = tokio::time::timeout(DETACH_WAIT, async {
            while let Ok(Some(message)) = self.output.message().await {
                if matches!(message.output, Some(ProcessOut::Detached(_))) {
                    return;
                }
            }
        })
        .await;
    }
}

/// The size of a terminal in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub rows: u16,
    pub cols: u16,
}

impl From<Size> for TerminalSize {
    fn from(size: Size) -> Self {
        Self {
            rows: size.rows.into(),
            cols: size.cols.into(),
        }
    }
}

/// A terminal Session the client is attached to: its id, its input, which may be cloned and
/// sent from several tasks, and its output. Dropping it detaches.
pub struct Terminal {
    id: u64,
    keys: Keys,
    output: tonic::Streaming<TerminalOutput>,
    /// An exit received whose receipt was still going out when a caller stopped waiting.
    exit: Option<ExitStatus>,
    /// Where in all the Session's output the output received ends, as a reattach names it.
    received: u64,
}

/// A Session as the server lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: u64,
    /// `terminal` or `process`.
    pub kind: String,
    /// The command; empty for the login shell.
    pub command: Vec<String>,
    /// Seconds since the Unix epoch.
    pub started: u64,
    /// Whether a client writes to it.
    pub attached: bool,
    /// How many clients watch it.
    pub watchers: u32,
    /// The identity of the client that writes, where it named one.
    pub writer: String,
    /// How the process ended, once it did.
    pub exit: Option<ExitStatus>,
}

/// The sending side of a terminal.
#[derive(Clone)]
pub struct Keys(mpsc::Sender<TerminalInput>);

/// What a terminal shows next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Bytes the terminal wrote.
    Output(Vec<u8>),
    /// The shell ended; the last event of a terminal.
    Exit(ExitStatus),
    /// Another client attached to the Session; the last event of this attach.
    TakenOver,
}

/// How a shell ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitStatus {
    /// The exit code; 0 where a signal ended the shell.
    pub code: i32,
    /// The signal that ended the shell, or 0.
    pub signal: i32,
}

impl ExitStatus {
    /// The status a shell reports for it: the code, or 128 plus the signal.
    pub fn as_shell_status(&self) -> i32 {
        if self.signal != 0 {
            128 + self.signal
        } else {
            self.code
        }
    }
}

impl Keys {
    async fn send(&self, input: Input) -> Result<(), ClientError> {
        self.0
            .send(TerminalInput { input: Some(input) })
            .await
            .map_err(|_| ClientError::Closed)
    }

    /// Types `data` into the terminal.
    pub async fn write(&self, data: &[u8]) -> Result<(), ClientError> {
        self.send(Input::Data(data.to_vec())).await
    }

    /// Tells the terminal its new size.
    pub async fn resize(&self, size: Size) -> Result<(), ClientError> {
        self.send(Input::Resize(size.into())).await
    }
}

impl Terminal {
    /// Tells the server the exit arrived, and waits up to two seconds for it to end the call,
    /// which says the receipt went in (§6). A second receipt finds the call ended.
    async fn confirm_exit(&mut self) {
        if self.keys.send(Input::ExitReceived(true)).await.is_ok() {
            let _ = tokio::time::timeout(DETACH_WAIT, async {
                while let Ok(Some(_)) = self.output.message().await {}
            })
            .await;
        }
    }

    /// Detaches from the Session once every key typed before reached it, and waits up to two
    /// seconds for the server to say so (API-sessions-resume-where-stopped §9). The shell runs
    /// on.
    pub async fn detach(mut self) {
        if self.keys.send(Input::Detach(true)).await.is_err() {
            return;
        }
        let _ = tokio::time::timeout(DETACH_WAIT, async {
            while let Ok(Some(message)) = self.output.message().await {
                if matches!(message.output, Some(Output::Detached(_))) {
                    return;
                }
            }
        })
        .await;
    }

    /// The id of the Session.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The input of the terminal.
    pub fn keys(&self) -> Keys {
        self.keys.clone()
    }

    /// Where in all the Session's output the output received ends, which a reattach names.
    pub fn received(&self) -> u64 {
        self.received
    }

    /// The next event, or `None` once the stream ended without one. An exit is confirmed to the
    /// server, which lets the Session go then (API-sessions-resume-where-stopped §6). It is
    /// cancel safe: an exit whose receipt a caller stopped waiting for comes from the next call.
    pub async fn next(&mut self) -> Result<Option<Event>, ClientError> {
        if let Some(status) = self.exit {
            self.confirm_exit().await;
            self.exit = None;
            return Ok(Some(Event::Exit(status)));
        }
        loop {
            let Some(message) = self.output.message().await.map_err(ClientError::Call)? else {
                return Ok(None);
            };
            match message.output {
                Some(Output::Data(data)) => {
                    self.received += data.len() as u64;
                    return Ok(Some(Event::Output(data)));
                }
                Some(Output::Exit(exit)) => {
                    let status = ExitStatus {
                        code: exit.code,
                        signal: exit.signal,
                    };
                    self.exit = Some(status);
                    self.confirm_exit().await;
                    self.exit = None;
                    return Ok(Some(Event::Exit(status)));
                }
                Some(Output::TakenOver(_)) => return Ok(Some(Event::TakenOver)),
                Some(Output::From(offset)) => self.received = offset,
                Some(Output::Session(_) | Output::Detached(_)) | None => continue,
            }
        }
    }
}

/// The number of a signal given by name, with or without `SIG`, or by number from 1 to 64, as
/// Linux on x86_64 and aarch64 numbers it: a Workspace's process receives it there, whatever the
/// host is.
pub fn signal_number(name: &str) -> Result<i32, String> {
    if let Ok(number) = name.parse::<i32>() {
        return if (1..=64).contains(&number) {
            Ok(number)
        } else {
            Err(format!("no signal {number}"))
        };
    }
    let upper = name.to_ascii_uppercase();
    let bare = upper.strip_prefix("SIG").unwrap_or(&upper);
    Ok(match bare {
        "HUP" => 1,
        "INT" => 2,
        "QUIT" => 3,
        "KILL" => 9,
        "USR1" => 10,
        "USR2" => 12,
        "TERM" => 15,
        "CONT" => 18,
        "STOP" => 19,
        "WINCH" => 28,
        _ => return Err(format!("no signal '{name}'")),
    })
}

/// The sending half of hyper's HTTP/2 connection as the tower service the generated client calls.
#[derive(Clone)]
struct Http2(SendRequest<tonic::body::Body>);

impl tower::Service<http::Request<tonic::body::Body>> for Http2 {
    type Response = http::Response<Incoming>;
    type Error = hyper::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.0.poll_ready(cx)
    }

    fn call(&mut self, request: http::Request<tonic::body::Body>) -> Self::Future {
        Box::pin(self.0.send_request(request))
    }
}

#[cfg(test)]
mod signal_tests {
    use super::signal_number;

    #[test]
    fn signals_are_read_by_linux_name_and_number() {
        assert_eq!(signal_number("TERM"), Ok(15));
        assert_eq!(signal_number("sigusr1"), Ok(10));
        assert_eq!(signal_number("2"), Ok(2));
        assert!(signal_number("NOPE").unwrap_err().contains("NOPE"));
        assert!(signal_number("99").is_err());
    }
}
