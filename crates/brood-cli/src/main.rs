//! `brood`: runs many Dev Containers side by side and drives each through its Brood Server.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use brood_client::claude::{self, ClaudeState};
use brood_client::{ClientError, Connection, Event, ProcessEvent, Size};
use brood_core::workspace::{self, Outcome};
use brood_core::{Backend, DockerBackend, open_tunnel, restart_server, server_dir};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "brood",
    version,
    about = "Drive many Dev Containers from one CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start a local folder or a Git URL as a Workspace from its devcontainer.json, and place
    /// the Brood Server. A Git URL is cloned into the volume dc-projects, or into --into.
    Up {
        /// The folder that holds the Dev Container definition, or a Git URL.
        source: String,
        /// Clone a Git URL into the subfolder <name> of this host folder instead of the volume,
        /// and start it as a local folder.
        #[arg(long, value_name = "FOLDER")]
        into: Option<std::path::PathBuf>,
        /// Install no Claude Code where the Workspace lacks it.
        #[arg(long)]
        no_claude: bool,
        /// Run the initializeCommand of a Git URL's definition on this host; read it first.
        #[arg(long)]
        allow_host_command: bool,
    },
    /// List the Workspaces with their name, source, and state.
    Ls,
    /// Serve the local API and the web UI on 127.0.0.1, and print the UI's URL with a one-time
    /// token. Runs until it is stopped.
    Serve {
        /// The port to listen on; one the system picks where it is 0.
        #[arg(long, default_value_t = 0)]
        port: u16,
    },
    /// Remove a Workspace's container with all it runs. Its clone or host folder stays, so that
    /// `brood up` brings it back. Where Sessions run, brood asks first on a terminal and refuses
    /// elsewhere, unless --force is given.
    Rm {
        /// The name of the Workspace.
        name: String,
        /// Remove it although Sessions run in it.
        #[arg(long)]
        force: bool,
    },
    /// Make a Workspace current for the commands given no container.
    Use {
        /// The name of the Workspace.
        name: String,
    },
    /// Place the Brood Server into a running container and print what its Handshake reports.
    Ping {
        /// The name or id of a running container; the current Workspace's where none is given.
        container: Option<String>,
    },
    /// End the Brood Server that runs in the container, with every Session it holds, and start
    /// the Brood Server of this brood. Needed when the running one speaks another protocol.
    RestartServer {
        /// The name or id of a running container; the current Workspace's where none is given.
        container: Option<String>,
    },
    /// Serve the Workspace's forwardPorts on 127.0.0.1 of this host, each carried through the
    /// Exec Tunnel, until stopped or until the Workspace stops.
    Forward {
        /// The Workspace's name, or a running container's name or id; the current Workspace's
        /// where none is given.
        container: Option<String>,
    },
    /// Run a command in the container without a terminal, as a Session that runs on when brood
    /// ends: its output on brood's own streams, brood's input on its input. brood ends with the
    /// command's exit status. Ctrl-C reaches the command; another signal detaches with 128 and
    /// its number, and a lost connection or a takeover with 1.
    Exec {
        /// The name or id of a running container; the current Workspace's where none is given.
        container: Option<String>,
        /// The command and its arguments, after `--`.
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Start Claude Code in the Workspace's folder: interactively in a terminal, or headless with
    /// -p, printing its result. brood ends with Claude Code's exit status.
    Claude {
        /// The name or id of a running container; the current Workspace's where none is given.
        container: Option<String>,
        /// Run headless with this prompt and print the result.
        #[arg(short, long, allow_hyphen_values = true)]
        prompt: Option<String>,
        /// More arguments for Claude Code, after `--`.
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// List the Sessions in the container: the terminals and processes that run on there,
    /// attached or not.
    Sessions {
        /// The name or id of a running container; the current Workspace's where none is given.
        container: Option<String>,
    },
    /// Attach to a Session again, with the output it kept: a terminal to the local terminal, a
    /// command to brood's streams. brood ends with the Session's exit status. Ctrl-P Ctrl-Q
    /// detaches from a terminal with 0; a signal detaches with 128 and its number, and a lost
    /// connection or a takeover with 1.
    Attach {
        /// The id `brood sessions` lists.
        id: u64,
        /// The name or id of a running container; the current Workspace's where none is given.
        container: Option<String>,
    },
    /// Open an interactive terminal: the container user's login shell, as a Session that runs on
    /// when brood ends. brood ends with the shell's exit status. Ctrl-P Ctrl-Q detaches with 0; a
    /// signal detaches with 128 and its number, and a lost connection or a takeover with 1.
    Shell {
        /// The name or id of a running container; the current Workspace's where none is given.
        container: Option<String>,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let done = match Cli::parse().command {
        Command::Up {
            source,
            into,
            no_claude,
            allow_host_command,
        } => up(&source, into.as_deref(), !no_claude, allow_host_command).await,
        Command::Ls => ls().await,
        Command::Serve { port } => serve(port).await,
        Command::Use { name } => use_workspace(&name).await,
        Command::Rm { name, force } => rm(&name, force).await,
        Command::Ping { container } => ping(container.as_deref()).await,
        Command::RestartServer { container } => restart(container.as_deref()).await,
        Command::Forward { container } => forward(container.as_deref()).await,
        Command::Claude {
            container,
            prompt,
            args,
        } => {
            let status = match claude(container.as_deref(), prompt, args).await {
                Ok(status) => status,
                Err(error) => {
                    eprintln!("brood: {error}");
                    1
                }
            };
            // The reader of standard input blocks in a thread the runtime would wait for.
            std::process::exit(status);
        }
        Command::Exec { container, command } => {
            let status = match exec(container.as_deref(), &command, false, "", true).await {
                Ok(status) => status,
                Err(error) => {
                    eprintln!("brood: {error}");
                    1
                }
            };
            // The reader of standard input blocks in a thread the runtime would wait for.
            std::process::exit(status);
        }
        Command::Sessions { container } => sessions(container.as_deref()).await,
        Command::Attach { id, container } => {
            let status = match attach(container.as_deref(), id).await {
                Ok(status) => status,
                Err(error) => {
                    eprintln!("brood: {error}");
                    1
                }
            };
            // The reader of standard input blocks in a thread the runtime would wait for.
            std::process::exit(status);
        }
        Command::Shell { container } => {
            let status = match shell(container.as_deref(), &[], "").await {
                Ok(status) => status,
                Err(error) => {
                    eprintln!("brood: {error}");
                    1
                }
            };
            // The reader of standard input blocks in a thread the runtime would wait for.
            std::process::exit(status);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("brood: {error}");
            ExitCode::FAILURE
        }
    }
}

type Done = Result<(), Box<dyn std::error::Error>>;

async fn up(
    source: &str,
    into: Option<&std::path::Path>,
    with_claude: bool,
    allow_host_command: bool,
) -> Done {
    let env = |name: &str| std::env::var(name).ok();
    // The checks that need no engine come first, so that a refused definition starts nothing.
    let checked = if brood_core::git::is_url(source) {
        None
    } else if into.is_some() {
        return Err(format!("--into clones a Git URL, and {source} is none").into());
    } else {
        Some(workspace::plan(std::path::Path::new(source), &env)?)
    };
    let backend = DockerBackend::connect()?;
    let progress = |phase: workspace::Phase| match (&phase, phase.detail()) {
        // A command's output goes out as it came.
        (workspace::Phase::Output(text), _) => eprint!("{text}"),
        (_, Some(detail)) => eprintln!("brood: {} {detail}", phase.key()),
        (_, None) => eprintln!("brood: {}", phase.key()),
    };
    let up = match checked {
        Some(plan) => workspace::up_with(&backend, plan, &progress).await?,
        None => {
            let host_user = brood_core::git::host_user();
            workspace::start(
                &backend,
                source,
                into,
                &host_user,
                &env,
                allow_host_command,
                &progress,
            )
            .await?
        }
    };
    let notice = |key: &'static str| eprintln!("brood: {key}");
    let ready = brood_api::after_start::run(
        &backend,
        &up,
        &server_dir()?,
        with_claude,
        &notice,
        &progress,
    )
    .await?;
    let claude = match ready.claude {
        None => "skipped".to_string(),
        Some(ClaudeState::Unavailable(reason)) => format!("unavailable ({reason})"),
        Some(state) => state.key().to_string(),
    };
    let hello = ready.connection.hello();
    println!("workspace: {}", up.name);
    println!("source:    {}", up.source);
    println!(
        "container: {} ({})",
        workspace::short(&up.container),
        match up.outcome {
            Outcome::Created => "created",
            Outcome::Started => "started again",
            Outcome::Running => "running already",
        }
    );
    println!("folder:    {}", up.folder);
    println!("user:      {}", hello.user);
    println!("server:    brood-server {}", hello.server_version);
    println!("claude:    {claude}");
    Ok(())
}

async fn ls() -> Done {
    let backend = DockerBackend::connect()?;
    let workspaces = workspace::list(&backend).await?;
    let current = std::fs::read_to_string(workspace::current_file()?).unwrap_or_default();
    let width = workspaces
        .iter()
        .map(|w| w.name.len())
        .max()
        .unwrap_or(0)
        .max(4);
    println!("  {:width$}  {:10}  SOURCE", "NAME", "STATE");
    for w in &workspaces {
        let mark = if w.name == current.trim() { '*' } else { ' ' };
        println!("{mark} {:width$}  {:10}  {}", w.name, w.state, w.source);
    }
    Ok(())
}

async fn serve(port: u16) -> Done {
    let backend = DockerBackend::connect()?;
    let listener = brood_api::bind(port).await?;
    let token = brood_api::new_token()?;
    println!("brood serve: open {}", brood_api::url(&listener, &token)?);
    println!("brood serve: the token is new at each start; stop with Ctrl-C");
    brood_api::serve(
        listener,
        backend,
        brood_api::Settings::new(server_dir()?, token),
    )
    .await?;
    Ok(())
}

/// Holds the forwards of a Workspace in the foreground (API-ports-forwarded-through-tunnel §6).
async fn forward(given: Option<&str>) -> Done {
    let backend = DockerBackend::connect()?;
    // A Workspace's name first, as `brood forward [<name>]` takes it; otherwise a container.
    let container = match given {
        Some(name) => workspace::container_of(&backend, name).await?,
        None => target(&backend, None).await?,
    };
    let ports = backend.inspect(&container).await?.forward_ports;
    if ports.is_empty() {
        return Err(
            "the Workspace forwards no port: its definition lists none in forwardPorts".into(),
        );
    }
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let connection = Connection::connect(tunnel).await?;
    // Every port opens before any is served: a taken one ends the command, naming it (§5).
    let mut opened = brood_client::forward::open(&ports).await;
    if let Some(taken) = opened.first_taken() {
        return Err(taken.into());
    }
    for port in &ports {
        println!("forwarding http://127.0.0.1:{port} to port {port} in the Workspace");
    }
    println!("brood forward: stop with Ctrl-C");
    let failed = |e: String| eprintln!("brood forward: {e}");
    // The Exec Tunnel ends when the Workspace stops; a ping that fails tells of it (§7).
    match opened
        .hold(&connection, std::time::Duration::from_secs(2), failed)
        .await
    {
        brood_client::forward::Ended::Stopped => {
            println!("brood forward: the Workspace stopped; its ports are closed");
            Ok(())
        }
        brood_client::forward::Ended::Listener(e) => {
            Err(format!("brood forward: a port stopped listening: {e}").into())
        }
    }
}

/// Removes the Workspace `name`, after asking where Sessions run in it (G-16).
async fn rm(name: &str, force: bool) -> Done {
    let backend = DockerBackend::connect()?;
    let found = workspace::find(&backend, name).await?;
    if !force && found.state == "running" {
        let running = running_sessions(&backend, &found.container)
            .await
            .map_err(|e| {
                format!("cannot list the Sessions of '{name}': {e}; `--force` removes it anyway")
            })?;
        if !running.is_empty() {
            eprintln!("Sessions run in '{name}':");
            for info in &running {
                let command = if info.command.is_empty() {
                    "(login shell)".to_string()
                } else {
                    info.command.join(" ")
                };
                eprintln!("  {}  {}  {command}", info.id, info.kind);
            }
            if !rustix::termios::isatty(std::io::stdin()) {
                return Err(format!(
                    "'{name}' keeps running; `brood rm {name} --force` removes it with them"
                )
                .into());
            }
            eprint!("Remove '{name}' with them? [y/N] ");
            let answer = tokio::task::spawn_blocking(|| {
                let mut line = String::new();
                std::io::stdin().read_line(&mut line).map(|_| line)
            })
            .await??;
            if !matches!(answer.trim(), "y" | "Y" | "yes") {
                return Err(format!("'{name}' keeps running").into());
            }
        }
    }
    let removed = workspace::remove(&backend, name, &workspace::current_file()?).await?;
    println!(
        "removed workspace {name} (container {}); {} stays",
        workspace::short(&removed.container),
        removed.source
    );
    Ok(())
}

/// The Sessions that run in `container`: those with no exit.
async fn running_sessions(
    backend: &DockerBackend,
    container: &str,
) -> Result<Vec<brood_client::SessionInfo>, Box<dyn std::error::Error>> {
    let tunnel = open_tunnel(backend, container, &server_dir()?).await?;
    let mut connection = Connection::connect(tunnel).await?;
    Ok(connection
        .sessions()
        .await?
        .into_iter()
        .filter(|info| info.exit.is_none())
        .collect())
}

async fn use_workspace(name: &str) -> Done {
    let backend = DockerBackend::connect()?;
    let chosen = workspace::use_workspace(&backend, name, &workspace::current_file()?).await?;
    println!("current workspace: {} ({})", chosen.name, chosen.state);
    Ok(())
}

/// The container a command acts on: the one given, or the current Workspace's.
async fn target(
    backend: &DockerBackend,
    given: Option<&str>,
) -> Result<String, Box<dyn std::error::Error>> {
    Ok(workspace::resolve(backend, given, &workspace::current_file()?).await?)
}

async fn ping(given: Option<&str>) -> Done {
    let started = Instant::now();
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let connection = Connection::connect(tunnel).await?;
    let hello = connection.hello();
    println!("server:   brood-server {}", hello.server_version);
    println!("protocol: {}", hello.protocol_version);
    println!("os:       {}", hello.os);
    println!("user:     {}", hello.user);
    println!("pid:      {}", hello.pid);
    println!("sessions: {}", hello.sessions);
    println!("time:     {} ms", started.elapsed().as_millis());
    Ok(())
}

/// Names the Brood Server that runs in the container and the Sessions it ends, ends it, and
/// starts the one of this brood (API-server-outlives-its-tunnel §9).
async fn restart(given: Option<&str>) -> Done {
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let server_dir = server_dir()?;
    let tunnel = open_tunnel(&backend, &container, &server_dir).await?;
    let hello = tokio::time::timeout(Duration::from_secs(10), Connection::connect(tunnel))
        .await
        .unwrap_or(Err(ClientError::Closed));
    let (version, protocol, sessions) = match hello {
        Ok(mut connection) => {
            // The Sessions this ends, by name (API-server-outlives-its-tunnel §9).
            let listed = tokio::time::timeout(Duration::from_secs(10), connection.sessions())
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default();
            for info in listed.into_iter().filter(|info| info.exit.is_none()) {
                let command = if info.command.is_empty() {
                    "(login shell)".to_string()
                } else {
                    info.command.join(" ")
                };
                println!("ending Session {} ({}): {command}", info.id, info.kind);
            }
            let hello = connection.hello();
            (
                hello.server_version.clone(),
                hello.protocol_version,
                hello.sessions,
            )
        }
        Err(ClientError::ProtocolMismatch {
            server,
            server_version,
            sessions,
            ..
        }) => (server_version, server, sessions),
        // A server that does not answer is the one a user restarts most.
        Err(e) => {
            eprintln!("brood restart-server: the running Brood Server does not answer: {e}");
            println!("ending the Brood Server that does not answer, and its Sessions");
            restart_server(&backend, &container, &server_dir).await?;
            return started(&backend, &container, &server_dir).await;
        }
    };
    println!("ending brood-server {version} (protocol {protocol}) and its {sessions} Session(s)");
    restart_server(&backend, &container, &server_dir).await?;
    started(&backend, &container, &server_dir).await
}

/// Starts the Brood Server of this brood by a tunnel, and names it.
async fn started(backend: &DockerBackend, container: &str, server_dir: &std::path::Path) -> Done {
    let tunnel = open_tunnel(backend, container, server_dir).await?;
    let connection = Connection::connect(tunnel).await?;
    let hello = connection.hello();
    println!(
        "started brood-server {} (protocol {}, pid {})",
        hello.server_version, hello.protocol_version, hello.pid
    );
    Ok(())
}

/// The status a shell ends with when it does not find the program.
const NOT_FOUND: i32 = 127;

/// Starts Claude Code in the Workspace's folder of the container given, or of the current
/// Workspace's: headless with `prompt`, otherwise in a terminal. Returns its exit status.
async fn claude(
    given: Option<&str>,
    prompt: Option<String>,
    args: Vec<String>,
) -> Result<i32, Box<dyn std::error::Error>> {
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let folder = backend.inspect(&container).await?.working_dir;
    let status = match prompt {
        Some(prompt) => {
            let mut all = vec!["-p".to_string(), prompt];
            all.extend(args);
            let command = claude::command(&all);
            // Claude Code reads a piped standard input into its prompt, up to its end. A terminal
            // has no end the user would type, so it gets none.
            let piped = !rustix::termios::isatty(std::io::stdin());
            exec(Some(&container), &command, true, &folder, piped).await?
        }
        None => shell(Some(&container), &claude::command(&args), &folder).await?,
    };
    if status == NOT_FOUND {
        eprintln!(
            "brood: Claude Code did not start in the Workspace (status {NOT_FOUND}); `brood up` \
             installs it where the image has bash and curl or wget"
        );
    }
    Ok(status)
}

/// Runs `command` in the container given, or in the current Workspace's, as a process Session,
/// through the login shell where `login` asks for it and in `cwd` where it is not empty. Returns
/// its exit status as a shell reports it, or a status of brood's own once brood left it. brood's
/// standard input goes to it where `input` asks for it; otherwise its input is closed at once
/// (API-sessions-outlive-their-client §8).
async fn exec(
    given: Option<&str>,
    command: &[String],
    login: bool,
    cwd: &str,
    input: bool,
) -> Result<i32, Box<dyn std::error::Error>> {
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let mut connection = Connection::connect(tunnel).await?;
    let process = connection.run_session(command, &[], cwd, login).await?;
    attached_process(process, input, true).await
}

/// Joins brood's standard streams to a process Session until it ends, another client takes it
/// over, or brood detaches. Ctrl-C, `SIGINT`, goes to the command; `SIGTERM`, `SIGHUP`, `SIGQUIT`,
/// and a lost tunnel detach. brood's input goes to the command where `input` asks for it, and its
/// end closes the command's input where `close` asks for it: an attach leaves the input open, for
/// the next client.
async fn attached_process(
    mut process: brood_client::Process,
    input: bool,
    close: bool,
) -> Result<i32, Box<dyn std::error::Error>> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::signal::unix::{SignalKind, signal};

    let id = process.id().unwrap_or_default();
    let mut interrupted = signal(SignalKind::interrupt())?;
    let mut terminated = signal(SignalKind::terminate())?;
    let mut hung_up = signal(SignalKind::hangup())?;
    let mut quit = signal(SignalKind::quit())?;
    let control = process.control();
    tokio::spawn(async move {
        let mut stdin = tokio::io::stdin();
        let mut buffer = vec![0u8; 16 * 1024];
        if input {
            loop {
                match stdin.read(&mut buffer).await {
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
    let (mut stdout, mut stderr) = (tokio::io::stdout(), tokio::io::stderr());
    let left = loop {
        tokio::select! {
            event = process.next() => match event {
                Ok(Some(ProcessEvent::Stdout(data))) => {
                    let written = match stdout.write_all(&data).await {
                        Ok(()) => stdout.flush().await,
                        Err(e) => Err(e),
                    };
                    // A reader that went away, as `head` does: the command gets SIGPIPE, and
                    // brood ends as a shell's pipeline does.
                    if let Err(e) = written {
                        if e.kind() == std::io::ErrorKind::BrokenPipe {
                            // The signal goes out before brood ends, and the command's end with
                            // it, within a bound: a Session gets no SIGHUP from a dropped call.
                            // A command that ignores SIGPIPE, as Python does, gets SIGHUP after
                            // two seconds, as a dropped call gave it before it was a Session.
                            for signal in [13, 1] {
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
                            return Ok(128 + 13);
                        }
                        return Err(e.into());
                    }
                }
                Ok(Some(ProcessEvent::Stderr(data))) => {
                    stderr.write_all(&data).await?;
                    stderr.flush().await?;
                }
                Ok(Some(ProcessEvent::Exit(status))) => return Ok(status.as_shell_status()),
                Ok(Some(ProcessEvent::TakenOver)) => {
                    eprintln!(
                        "another client took Session {id} over; it runs on there, and \
                         `brood attach {id}` attaches to it again"
                    );
                    return Ok(LEFT);
                }
                // A lost tunnel detaches too; the command runs on in the container.
                Ok(None) | Err(_) => break Left::Lost,
            },
            _ = interrupted.recv() => {
                let _ = process.control().signal(2).await;
            }
            _ = terminated.recv() => break Left::Signal(15),
            _ = hung_up.recv() => break Left::Signal(1),
            _ = quit.recv() => break Left::Signal(3),
        }
    };
    let status = match left {
        Left::Lost => {
            eprintln!("the connection to the Brood Server ended");
            LEFT
        }
        Left::Signal(number) => {
            process.detach().await;
            128 + number
        }
        // A command has no detach keys, and brood's own output fails in its own arm.
        Left::Keys | Left::Closed => LEFT,
    };
    eprintln!("detached from Session {id}; `brood attach {id}` attaches to it again");
    Ok(status)
}

/// Why brood left a Session it did not see end (API-sessions-outlive-their-client §8).
enum Left {
    /// The detach keys of a terminal: the user left on purpose, and brood ends with 0.
    Keys,
    /// A signal to brood: it ends with 128 and the signal's number, as a shell reports it.
    Signal(i32),
    /// The tunnel ended: it ends with `LEFT`.
    Lost,
    /// The local terminal took no more output: it ends with `LEFT`.
    Closed,
}

/// The status brood ends with when it left a Session without its exit, for a lost tunnel or a
/// takeover: never 0, so that a script does not take it for the command's success.
const LEFT: i32 = 1;

/// Starts a terminal Session in the container given, or in the current Workspace's, and connects
/// the local terminal to it. Returns the shell's exit status, or a status of brood's own once
/// brood left it (API-sessions-outlive-their-client §8). A `command` runs in the login shell in
/// place of an interactive shell, in `cwd` where it is not empty.
async fn shell(
    given: Option<&str>,
    command: &[String],
    cwd: &str,
) -> Result<i32, Box<dyn std::error::Error>> {
    terminal(given, Attach::Open { command, cwd }).await
}

/// Attaches to the Session `id` of the container given, or of the current Workspace's: a terminal
/// to the local terminal, a process to brood's standard streams.
async fn attach(given: Option<&str>, id: u64) -> Result<i32, Box<dyn std::error::Error>> {
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let mut connection = Connection::connect(tunnel).await?;
    let kind = connection
        .sessions()
        .await?
        .into_iter()
        .find(|info| info.id == id)
        .map(|info| info.kind)
        .ok_or_else(|| format!("no Session {id}; `brood sessions` lists them"))?;
    if kind == "process" {
        let process = connection.attach_process(id).await?;
        // brood's input goes to the command, as for `brood exec`; its end leaves the command's
        // input open, so that `< /dev/null` closes it for no later client.
        attached_process(process, true, false).await
    } else {
        drop(connection);
        terminal(Some(&container), Attach::Session(id)).await
    }
}

/// What a terminal connects to: a new Session, or one that runs.
enum Attach<'a> {
    Open { command: &'a [String], cwd: &'a str },
    Session(u64),
}

/// Connects the local terminal to a terminal Session, until the shell ends, the user detaches,
/// or another client takes it over.
async fn terminal(
    given: Option<&str>,
    attach: Attach<'_>,
) -> Result<i32, Box<dyn std::error::Error>> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::signal::unix::{SignalKind, signal};

    // Registered first, so that no resize between here and the open terminal is lost.
    let mut resized = signal(SignalKind::window_change())?;
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let mut connection = Connection::connect(tunnel).await?;
    let mut terminal = match attach {
        Attach::Open { command, cwd } => {
            let term = std::env::var("TERM").unwrap_or_default();
            connection
                .terminal_running(&term, local_size(), command, cwd)
                .await?
        }
        Attach::Session(id) => connection.attach(id, local_size()).await?,
    };
    let id = terminal.id();
    // Any end of brood but the shell's own detaches, once a Session runs; before, a signal ends
    // brood as it would end any program.
    let mut terminated = signal(SignalKind::terminate())?;
    let mut hung_up = signal(SignalKind::hangup())?;
    let mut interrupted = signal(SignalKind::interrupt())?;
    let mut quit = signal(SignalKind::quit())?;
    let _raw = RawMode::enter();

    // A channel, not a oneshot: the loop below polls it again after its sender is gone.
    let (detach, mut detached) = tokio::sync::mpsc::channel::<()>(1);
    let keys = terminal.keys();
    tokio::spawn(async move {
        let mut stdin = tokio::io::stdin();
        let mut buffer = vec![0u8; 4096];
        let mut filter = DetachKeys::default();
        while let Ok(n) = stdin.read(&mut buffer).await {
            if n == 0 {
                break;
            }
            let (typed, leave) = filter.feed(&buffer[..n]);
            if !typed.is_empty() && keys.write(&typed).await.is_err() {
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
        while resized.recv().await.is_some() {
            if keys.resize(local_size()).await.is_err() {
                break;
            }
        }
    });

    let mut stdout = tokio::io::stdout();
    let left = loop {
        tokio::select! {
            event = terminal.next() => match event {
                Ok(Some(Event::Output(data))) => {
                    let written = async {
                        stdout.write_all(&data).await?;
                        stdout.flush().await
                    };
                    if written.await.is_err() {
                        break Left::Closed;
                    }
                }
                Ok(Some(Event::Exit(status))) => return Ok(status.as_shell_status()),
                Ok(Some(Event::TakenOver)) => {
                    drop(_raw);
                    eprintln!(
                        "\r\nanother client took Session {id} over; it runs on there, and \
                         `brood attach {id}` attaches to it again"
                    );
                    return Ok(LEFT);
                }
                // A lost tunnel detaches too; the Session runs on in the container.
                Ok(None) | Err(_) => break Left::Lost,
            },
            // Only the detach keys detach; the end of standard input, which drops the sender,
            // leaves the Session attached until it ends, as before.
            Some(()) = detached.recv() => break Left::Keys,
            _ = terminated.recv() => break Left::Signal(15),
            _ = hung_up.recv() => break Left::Signal(1),
            _ = interrupted.recv() => break Left::Signal(2),
            _ = quit.recv() => break Left::Signal(3),
        }
    };
    drop(_raw);
    let status = match left {
        Left::Lost => {
            eprintln!("\r\nthe connection to the Brood Server ended");
            LEFT
        }
        Left::Closed => {
            eprintln!("\r\nthe local terminal closed");
            terminal.detach().await;
            LEFT
        }
        Left::Signal(number) => {
            terminal.detach().await;
            128 + number
        }
        // The keys typed before the detach reach the shell first.
        Left::Keys => {
            terminal.detach().await;
            0
        }
    };
    eprintln!("\r\ndetached from Session {id}; `brood attach {id}` attaches to it again");
    Ok(status)
}

/// The keys Ctrl-P Ctrl-Q, which detach from a terminal Session, as `docker attach` reads them.
/// Ctrl-P followed by another key passes on as both (API-sessions-outlive-their-client §8).
#[derive(Default)]
struct DetachKeys {
    /// A Ctrl-P that ended the last input, held back until the next key.
    held: bool,
}

impl DetachKeys {
    const CTRL_P: u8 = 0x10;
    const CTRL_Q: u8 = 0x11;

    /// The bytes to type for `input`, and whether the user asked to detach. The bytes before the
    /// detach keys are typed; those after them are dropped.
    fn feed(&mut self, input: &[u8]) -> (Vec<u8>, bool) {
        let mut typed = Vec::with_capacity(input.len() + 1);
        for &byte in input {
            if self.held {
                self.held = false;
                if byte == Self::CTRL_Q {
                    return (typed, true);
                }
                typed.push(Self::CTRL_P);
                if byte == Self::CTRL_P {
                    self.held = true;
                    continue;
                }
                typed.push(byte);
            } else if byte == Self::CTRL_P {
                self.held = true;
            } else {
                typed.push(byte);
            }
        }
        (typed, false)
    }
}

/// Prints the Sessions of the container given, or of the current Workspace's.
async fn sessions(given: Option<&str>) -> Done {
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let mut connection = Connection::connect(tunnel).await?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    println!("  ID  KIND      STATE       ATTACHED  STARTED  COMMAND");
    for info in connection.sessions().await? {
        let state = match info.exit {
            Some(exit) => format!("exited {}", exit.as_shell_status()),
            None => "running".into(),
        };
        let command = if info.command.is_empty() {
            "(login shell)".to_string()
        } else {
            info.command.join(" ")
        };
        println!(
            "{:>4}  {:<8}  {:<10}  {:<8}  {:>7}  {command}",
            info.id,
            info.kind,
            state,
            if info.attached { "yes" } else { "no" },
            ago(now.saturating_sub(info.started)),
        );
    }
    Ok(())
}

/// A span of seconds, as a listing shows it: `42s`, `5m`, `3h`, `2d`.
fn ago(seconds: u64) -> String {
    match seconds {
        s if s < 60 => format!("{s}s"),
        s if s < 3600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h", s / 3600),
        s => format!("{}d", s / 86_400),
    }
}

/// The size of the local terminal, or 24 by 80 where standard output is none.
fn local_size() -> Size {
    match rustix::termios::tcgetwinsize(std::io::stdout()) {
        Ok(size) if size.ws_row > 0 && size.ws_col > 0 => Size {
            rows: size.ws_row,
            cols: size.ws_col,
        },
        _ => Size { rows: 24, cols: 80 },
    }
}

/// The local terminal in raw mode, so every key goes to the remote shell; restored on drop.
/// Where standard input is no terminal, nothing changes.
struct RawMode(Option<rustix::termios::Termios>);

impl RawMode {
    fn enter() -> Self {
        use rustix::termios::{OptionalActions, isatty, tcgetattr, tcsetattr};
        let stdin = std::io::stdin();
        if !isatty(&stdin) {
            return Self(None);
        }
        let Ok(saved) = tcgetattr(&stdin) else {
            return Self(None);
        };
        let mut raw = saved.clone();
        raw.make_raw();
        match tcsetattr(&stdin, OptionalActions::Now, &raw) {
            Ok(()) => Self(Some(saved)),
            Err(_) => Self(None),
        }
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if let Some(saved) = &self.0 {
            let _ = rustix::termios::tcsetattr(
                std::io::stdin(),
                rustix::termios::OptionalActions::Now,
                saved,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: API-sessions-outlive-their-client
    use super::{DetachKeys, ago};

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
    fn a_span_shows_its_largest_unit() {
        assert_eq!(ago(42), "42s");
        assert_eq!(ago(300), "5m");
        assert_eq!(ago(3 * 3600 + 5), "3h");
        assert_eq!(ago(2 * 86_400), "2d");
    }
}
