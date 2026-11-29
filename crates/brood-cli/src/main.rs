//! `brood`: runs many Dev Containers side by side and drives each through its Brood Server.

use std::process::ExitCode;
use std::time::Instant;

use brood_client::claude::{self, ClaudeState};
use brood_client::{Event, ProcessEvent, Session, Size};
use brood_core::workspace::{self, Outcome};
use brood_core::{Backend, DockerBackend, open_tunnel, server_dir};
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
    /// Serve the Workspace's forwardPorts on 127.0.0.1 of this host, each carried through the
    /// Exec Tunnel, until stopped or until the Workspace stops.
    Forward {
        /// The Workspace's name, or a running container's name or id; the current Workspace's
        /// where none is given.
        container: Option<String>,
    },
    /// Run a command in the container without a terminal: its output on brood's own streams,
    /// brood's input on its input. brood ends with the command's exit status.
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
    /// Open an interactive terminal: the container user's login shell. brood ends with the
    /// shell's exit status.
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
        Command::Ping { container } => ping(container.as_deref()).await,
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
    let tunnel = open_tunnel(&backend, &up.container, &server_dir()?).await?;
    let mut session = Session::connect(tunnel).await?;
    // Claude Code, where the Workspace lacks it (OPS-claude-installed-by-official-installer).
    // It never ends `brood up`: the Workspace runs either way.
    let claude = if !with_claude {
        "skipped".to_string()
    } else {
        let installing = || eprintln!("brood: installing-claude");
        match session.ensure_claude(claude::INSTALLER, installing).await {
            ClaudeState::Unavailable(reason) => format!("unavailable ({reason})"),
            state => state.key().to_string(),
        }
    };
    // The lifecycle commands, after the server is placed and Claude Code installed
    // (SEC-lifecycle-and-host-commands §6).
    brood_api::lifecycle::run(&mut session, &up.create_commands, &up.folder, &progress).await?;
    if !up.create_commands.is_empty() {
        workspace::mark_created(&backend, &up.container).await?;
    }
    brood_api::lifecycle::run(&mut session, &up.start_commands, &up.folder, &progress).await?;
    let hello = session.hello();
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
        Some(name) => match workspace::find(&backend, name).await {
            Ok(found) => found.container,
            Err(_) => name.to_string(),
        },
        None => target(&backend, None).await?,
    };
    let ports = backend.inspect(&container).await?.forward_ports;
    if ports.is_empty() {
        return Err(
            "the Workspace forwards no port: its definition lists none in forwardPorts".into(),
        );
    }
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let mut session = Session::connect(tunnel).await?;
    // Every port opens before any is served: a taken one ends the command, naming it (§5).
    let mut listeners = Vec::new();
    for port in &ports {
        listeners.push((*port, brood_client::forward::listen(*port).await?));
    }
    for port in &ports {
        println!("forwarding http://127.0.0.1:{port} to port {port} in the Workspace");
    }
    println!("brood forward: stop with Ctrl-C");
    let serving = futures_util::future::join_all(listeners.into_iter().map(|(port, listener)| {
        let session = session.clone_handle();
        async move {
            let failed = |e: String| eprintln!("brood forward: {e}");
            brood_client::forward::serve(&session, listener, port, failed).await
        }
    }));
    // The Exec Tunnel ends when the Workspace stops; a ping that fails tells of it (§7).
    let watching = async {
        let mut sequence = 0;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            sequence += 1;
            if session.ping(sequence).await.is_err() {
                return;
            }
        }
    };
    tokio::select! {
        _ = serving => Err("brood forward: a port stopped listening".into()),
        () = watching => {
            println!("brood forward: the Workspace stopped; its ports are closed");
            Ok(())
        }
    }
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
    let session = Session::connect(tunnel).await?;
    let hello = session.hello();
    println!("server:   brood-server {}", hello.server_version);
    println!("protocol: {}", hello.protocol_version);
    println!("os:       {}", hello.os);
    println!("user:     {}", hello.user);
    println!("time:     {} ms", started.elapsed().as_millis());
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

/// Runs `command` in the container given, or in the current Workspace's, through the login
/// shell where `login` asks for it and in `cwd` where it is not empty, and returns its exit
/// status as a shell reports it. brood's standard input goes to it where `input` asks for it;
/// otherwise its input is closed at once.
async fn exec(
    given: Option<&str>,
    command: &[String],
    login: bool,
    cwd: &str,
    input: bool,
) -> Result<i32, Box<dyn std::error::Error>> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let mut session = Session::connect(tunnel).await?;
    let mut process = if login {
        session.run_in_login_shell(command, &[], cwd).await?
    } else {
        session.run(command, &[], cwd).await?
    };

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
        let _ = control.close_stdin().await;
    });
    let (mut stdout, mut stderr) = (tokio::io::stdout(), tokio::io::stderr());
    loop {
        match process.next().await? {
            Some(ProcessEvent::Stdout(data)) => {
                let written = match stdout.write_all(&data).await {
                    Ok(()) => stdout.flush().await,
                    Err(e) => Err(e),
                };
                // A reader that went away, as `head` does: end as a shell's pipeline does, and
                // the dropped call hangs the command up.
                if let Err(e) = written {
                    if e.kind() == std::io::ErrorKind::BrokenPipe {
                        return Ok(128 + 13);
                    }
                    return Err(e.into());
                }
            }
            Some(ProcessEvent::Stderr(data)) => {
                stderr.write_all(&data).await?;
                stderr.flush().await?;
            }
            Some(ProcessEvent::Exit(status)) => return Ok(status.as_shell_status()),
            None => return Err("the Brood Server ended the command without its exit status".into()),
        }
    }
}

/// Connects the local terminal to a shell in the container given, or in the current Workspace's,
/// and returns the shell's exit status. A `command` runs in the login shell in place of an
/// interactive session, in `cwd` where it is not empty.
async fn shell(
    given: Option<&str>,
    command: &[String],
    cwd: &str,
) -> Result<i32, Box<dyn std::error::Error>> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    // Registered first, so that no resize between here and the open terminal is lost.
    let mut resized =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::window_change())?;
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let tunnel = open_tunnel(&backend, &container, &server_dir()?).await?;
    let mut session = Session::connect(tunnel).await?;
    let term = std::env::var("TERM").unwrap_or_default();
    let mut terminal = session
        .terminal_running(&term, local_size(), command, cwd)
        .await?;
    let _raw = RawMode::enter();

    let keys = terminal.keys();
    tokio::spawn(async move {
        let mut stdin = tokio::io::stdin();
        let mut buffer = vec![0u8; 4096];
        while let Ok(n) = stdin.read(&mut buffer).await {
            if n == 0 || keys.write(&buffer[..n]).await.is_err() {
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
    loop {
        match terminal.next().await? {
            Some(Event::Output(data)) => {
                stdout.write_all(&data).await?;
                stdout.flush().await?;
            }
            Some(Event::Exit(status)) => return Ok(status.as_shell_status()),
            None => return Err("the Brood Server ended the terminal without an exit status".into()),
        }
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
