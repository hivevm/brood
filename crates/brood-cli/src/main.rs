//! `brood`: runs many Dev Containers side by side and drives each through its Brood Server.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use brood_api::after_start::Wanted;
use brood_client::claude::{self, ClaudeState};
use brood_client::{ClientError, Connection, Size};
use brood_core::logins::Logins;
use brood_core::phases::{self, Outcome};
use brood_core::removal;
use brood_core::start_steps;
use brood_core::workspace;
use brood_core::{Backend, DockerBackend, open_tunnel, restart_server, servers, settings};
use clap::{Parser, Subcommand};

mod daemon;
mod run;
mod session;

#[derive(Parser)]
#[command(
    name = "brood",
    version,
    about = "Drive many Dev Containers from one CLI"
)]
struct Cli {
    /// The keys that detach from a terminal Session, in `docker`'s form, such as `ctrl-x,x`;
    /// BROOD_DETACH_KEYS where not given, Ctrl-P Ctrl-Q where neither is.
    #[arg(long, global = true, value_name = "KEYS")]
    detach_keys: Option<String>,
    #[command(subcommand)]
    command: Command,
}

/// The detach keys of this run, from `--detach-keys`; read once `main` parsed the arguments.
static DETACH_KEYS: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

#[derive(Subcommand)]
enum Command {
    /// Start a local folder or a Git URL as a Workspace from its devcontainer.json, and place
    /// the Brood Server. A Git URL is cloned into the volume dc-projects, or into --into.
    Up {
        /// The folder that holds the Dev Container definition, or a Git URL.
        source: String,
        /// Clone a Git URL into the subfolder <name> of this host folder instead of the volume;
        /// '' for the volume where the setting start.cloneInto names a folder.
        #[arg(long, value_name = "FOLDER")]
        into: Option<std::ffi::OsString>,
        #[command(flatten)]
        options: StartOptions,
    },
    /// List the Workspaces with their name, source, and state.
    Ls,
    /// List the settings, which give options their defaults, each with its value and where that
    /// comes from; or set one, or take one back.
    Settings {
        /// The setting to set, such as start.claude.
        #[arg(requires = "value")]
        key: Option<String>,
        /// Its value.
        value: Option<String>,
        /// Take this setting back to its built-in value.
        #[arg(long, value_name = "KEY", conflicts_with = "key")]
        unset: Option<String>,
    },
    /// Trust a source, or take it off the list: which Git URLs get the host's logins without
    /// --logins. brood keeps no profiles of logins.
    Logins {
        #[command(subcommand)]
        action: LoginsAction,
    },
    /// Serve the local API and the web UI on 127.0.0.1, and print the UI's URL with a token
    /// that is new at each start. Runs until it is stopped.
    Serve {
        /// The port to listen on; one the system picks where it is 0. Without it, the port of the
        /// last brood serve where it is free, else one the system picks.
        #[arg(long)]
        port: Option<u16>,
        /// Send the metrics, logs, and traces of brood serve and its Workspaces to the OTLP
        /// collector at this base URL, such as http://localhost:4318. Without it,
        /// OTEL_EXPORTER_OTLP_ENDPOINT names the collector, else the setting telemetry.otlp;
        /// without any, nothing is sent. The settings telemetry.* choose the protocol and the
        /// signals.
        #[arg(long, value_name = "URL")]
        otlp: Option<String>,
    },
    /// Remove a Workspace's container with all it runs. Its clone or host folder stays, so that
    /// `brood up` brings it back. Where Sessions run, brood asks first on a terminal and refuses
    /// elsewhere. Where they cannot be listed, as in a paused Workspace, it refuses. --force
    /// removes it all the same. On a terminal, brood asks whether to keep its folder of Claude
    /// Code's data, and keeps it on an empty answer; elsewhere it keeps it.
    Rm {
        /// The name of the Workspace.
        name: String,
        /// Remove it although Sessions run in it.
        #[arg(long)]
        force: bool,
        /// Keep or remove its folder of Claude Code's data, without asking.
        #[arg(long, value_name = "keep|remove")]
        claude_data: Option<ClaudeData>,
    },
    /// The folders of Claude Code's data that the Workspaces keep, and those their removal left.
    ClaudeData {
        #[command(subcommand)]
        action: ClaudeDataAction,
    },
    /// Replace a Workspace's container with a new one of its source and its devcontainer.json as
    /// they are now. Its clone or host folder and its volumes stay; what was installed in the
    /// container by hand goes. The new one gets the logins and the display the old one had, unless
    /// an option names others. The old one goes once the new image is there, so that a refused
    /// definition or a failed build leaves it as it was. Where Sessions run, brood asks first, as
    /// `brood rm` does.
    Rebuild {
        /// The name of the Workspace.
        name: String,
        /// Pull the base image again, and build and install everything anew.
        #[arg(long)]
        no_cache: bool,
        /// Rebuild it although Sessions run in it.
        #[arg(long)]
        force: bool,
        #[command(flatten)]
        options: StartOptions,
    },
    /// Stop a Workspace's container with all it runs, and keep it, so that `brood up` starts it
    /// again. Where Sessions run, brood asks first on a terminal and refuses elsewhere. Where they
    /// cannot be listed, as in a paused Workspace, it refuses. --force stops it all the same.
    Stop {
        /// The name of the Workspace.
        name: String,
        /// Stop it although Sessions run in it.
        #[arg(long)]
        force: bool,
    },
    /// End a Session by its id, without attaching to it: a signal to its process group, SIGTERM
    /// unless --signal names another.
    Kill {
        /// The id `brood sessions` lists.
        id: u64,
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        container: Option<String>,
        /// The signal, by name, as TERM or SIGKILL, or by number.
        #[arg(long, default_value = "TERM")]
        signal: String,
    },
    /// Make a Workspace current for the commands given no Workspace.
    Use {
        /// The name of the Workspace.
        name: String,
    },
    /// Place the Brood Server into a running container and print what its Handshake reports.
    Ping {
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        container: Option<String>,
    },
    /// End the Brood Server that runs in the container, with every Session it holds, and start
    /// the Brood Server of this brood. Needed when the running one speaks another protocol.
    RestartServer {
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        container: Option<String>,
    },
    /// Show the forwards of a Workspace as brood daemon holds them, starting the daemon where none
    /// runs, until stopped or until the Workspace stops: its forwardPorts and the ports its
    /// processes open, on 127.0.0.1 of this host. It holds no forward itself; with --host-port,
    /// it holds those host ports while it runs.
    Forward {
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        container: Option<String>,
        /// A port of this host's 127.0.0.1 that the Workspace reaches as localhost:<PORT> while
        /// this command runs, such as a browser's debugging port; given once or more.
        #[arg(long = "host-port", value_name = "PORT")]
        host_ports: Vec<u16>,
    },
    /// Run a command in the container without a terminal, as a Session that runs on when brood
    /// ends: its output on brood's own streams, brood's input on its input. brood ends with the
    /// command's exit status. Ctrl-C reaches the command; another signal detaches with 128 and
    /// its number, and a lost connection or a takeover with 1.
    Exec {
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        container: Option<String>,
        /// The command and its arguments, after `--`.
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Start Claude Code in the Workspace's folder: interactively in a terminal, or headless with
    /// -p, printing its result. brood ends with Claude Code's exit status.
    Claude {
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        container: Option<String>,
        /// Run headless with this prompt and print the result.
        #[arg(short, long, allow_hyphen_values = true)]
        prompt: Option<String>,
        /// More arguments for Claude Code, after `--`.
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Run a task of the Workspace's .vscode/tasks.json, after the tasks it depends on, attached as
    /// brood exec runs a command; a background task runs on as a Session. Lists the tasks where
    /// none is given.
    Task {
        /// The task's label.
        label: Option<String>,
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        #[arg(long)]
        container: Option<String>,
    },
    /// Run a configuration of the Workspace's .vscode/launch.json without a debugger, after its
    /// preLaunchTask, and open the host's browser where its serverReadyAction asks. Lists the
    /// configurations and compounds where none is given.
    Launch {
        /// The configuration's or the compound's name.
        name: Option<String>,
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        #[arg(long)]
        container: Option<String>,
    },
    /// Show what the running Workspaces use now, as the engine counts it: CPU, memory, and
    /// processes. Given a Workspace or a container, show it alone, with the peaks since it started
    /// and its limits.
    Stats {
        /// A running Workspace's name, else a running container's name or id; every
        /// running Workspace where none is given.
        container: Option<String>,
    },
    /// List the Sessions in the container: the terminals and processes that run on there,
    /// attached or not.
    Sessions {
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        container: Option<String>,
    },
    /// Attach to a Session again, with the output it kept: a terminal to the local terminal, a
    /// command to brood's streams. brood ends with the Session's exit status. Ctrl-P Ctrl-Q
    /// detaches from a terminal with 0; a signal detaches with 128 and its number, and a lost
    /// connection or a takeover with 1.
    Attach {
        /// The id `brood sessions` lists.
        id: u64,
        /// Watch it: see its output without typing into it or taking it over.
        #[arg(long)]
        watch: bool,
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        container: Option<String>,
    },
    /// Hold the forwards of every running Workspace in the foreground, until stopped; `brood up`
    /// and `brood forward` start it in the background where none runs.
    Daemon {
        #[command(subcommand)]
        action: Option<DaemonAction>,
    },
    /// Open an interactive terminal: the container user's login shell, as a Session that runs on
    /// when brood ends. brood ends with the shell's exit status. Ctrl-P Ctrl-Q detaches with 0; a
    /// signal detaches with 128 and its number, and a lost connection or a takeover with 1.
    Shell {
        /// A Workspace's name, else a running container's name or id; the current Workspace's where
        /// none is given.
        container: Option<String>,
    },
}

/// What becomes of a removed Workspace's folder of Claude Code's data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
enum ClaudeData {
    Keep,
    Remove,
}

/// What `brood claude-data` does with the folders of Claude Code's data.
#[derive(Subcommand)]
enum ClaudeDataAction {
    /// List each folder: its name, its source, its Workspace or none, and its size.
    Ls,
    /// Remove a folder whose Workspace is gone, with its record. One whose Workspace exists goes
    /// with `brood rm <name> --claude-data remove`.
    Rm {
        /// The folder's name, which is its Workspace's.
        name: String,
    },
}

/// What `brood logins` does with the trusted sources.
#[derive(Subcommand)]
enum LoginsAction {
    /// Trust a source: each new Workspace from a Git URL that matches gets these logins without
    /// --logins. Whoever can write to the repository can then use them.
    Trust {
        /// One repository, such as github.com/hivevm/brood, or an owner's, such as
        /// 'github.com/hivevm/*'.
        source: String,
        /// host for the host's logins, none to leave one repository out, or host:claude or
        /// host:gh for that program's alone.
        choice: String,
    },
    /// Take a source off the list of trusted ones. A container that exists keeps its logins.
    Untrust {
        /// The source, as the setting logins.trusted lists it.
        source: String,
    },
}

/// How `brood up` starts a Workspace, and `brood rebuild` the new container of one.
#[derive(clap::Args)]
struct StartOptions {
    /// Install Claude Code where the Workspace lacks it, as without a setting.
    #[arg(long, conflicts_with = "no_claude")]
    claude: bool,
    /// Install no Claude Code where the Workspace lacks it.
    #[arg(long)]
    no_claude: bool,
    /// Install gh where the Workspace lacks it, as without a setting.
    #[arg(long, conflicts_with = "no_gh")]
    gh: bool,
    /// Install no gh where the Workspace lacks it.
    #[arg(long)]
    no_gh: bool,
    /// Run the initializeCommand of a Git URL's definition on this host; read it first.
    #[arg(long)]
    allow_host_command: bool,
    /// The logins of Claude Code and gh a new Workspace gets: host for the host's own, or none.
    /// With :claude or :gh behind it, as in host:gh, only that program gets the host's login.
    /// Without the option, a local folder's gets what the settings logins.claude and logins.gh
    /// say, gh's by a GitHub remote of its repository where logins.gh is auto; a Git URL's gets
    /// what a trusted source gives, else none; read its definition first.
    #[arg(long, value_name = "CHOICE")]
    logins: Option<String>,
    /// The same as --logins host; refused beside another choice of --logins.
    #[arg(long)]
    share_logins: bool,
    /// The git configuration a new Workspace gets: host for a read-only copy of this host's,
    /// read at git's system level, none, or the name of a git profile of the settings. Without
    /// the option, the setting git.default; a rebuild keeps the old container's.
    #[arg(long, value_name = "CHOICE")]
    git: Option<String>,
    /// Let a Git URL's Workspace reach the ports of this host's loopback that its
    /// definition's customizations.brood.hostPorts names; read its definition first. Without
    /// the option, a Git URL's start that reaches such a port is refused, and names it.
    #[arg(long)]
    allow_host_ports: bool,
    /// Let a Git URL's definition expose an appPort on the host address it names, such as
    /// 0.0.0.0, where the network reaches it; without the option it is served on 127.0.0.1.
    #[arg(long)]
    allow_exposure: bool,
    /// Let a Git URL's definition mount this path of the host, and none below or above it;
    /// may be given several times, and holds for this start alone.
    #[arg(long, value_name = "PATH")]
    allow_host_path: Vec<std::path::PathBuf>,
    /// Let a Git URL's definition read this variable of the host; may be given several times,
    /// and holds for this start alone.
    #[arg(long, value_name = "NAME")]
    allow_host_env: Vec<String>,
    /// Show the Workspace's windows on this host's display: its Wayland socket, its X11
    /// display, and its GPU. Any process in the Workspace can then read an X11 screen and
    /// its keys. Linux hosts only; takes effect when the container is created.
    #[arg(long)]
    display: bool,
}

impl StartOptions {
    /// What the options ask for, a clone into `into`, as `start_steps` takes it. The CLI passes
    /// no collector and no pin of a host command (ARC-start-removal-steps-shared §6.3, §6.4).
    fn asked(self, into: Option<std::ffi::OsString>) -> Result<start_steps::Options, String> {
        let logins = self.logins.map(|text| Logins::parse(&text)).transpose();
        let logins = logins.map_err(|e| e.to_string())?;
        let git = self.git.as_deref().map(brood_core::git_config::Git::parse);
        let git = git.transpose().map_err(|e| e.to_string())?;
        Ok(start_steps::Options {
            into,
            claude: (self.claude || self.no_claude).then_some(self.claude),
            gh: (self.gh || self.no_gh).then_some(self.gh),
            otlp: None,
            logins,
            share_logins: self.share_logins,
            git,
            allow_host_command: self.allow_host_command,
            host_command: None,
            allow_host_ports: self.allow_host_ports,
            allow_exposure: self.allow_exposure,
            allowed: brood_core::host_access::Allowed {
                paths: self.allow_host_path,
                env: self.allow_host_env,
            },
            display: self.display,
        })
    }
}

/// What `brood daemon` does with the daemon that runs.
#[derive(Subcommand)]
enum DaemonAction {
    /// List the forwards it holds, by Workspace.
    Status,
    /// End it, which closes every forward it holds.
    Stop,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let _ = DETACH_KEYS.set(cli.detach_keys);
    let done = match cli.command {
        Command::Up {
            source,
            into,
            options,
        } => match options.asked(into) {
            Ok(asked) => up(&source, asked).await,
            Err(error) => Err(error.into()),
        },
        Command::Rebuild {
            name,
            no_cache,
            force,
            options,
        } => match options.asked(Some("".into())) {
            Ok(asked) => rebuild(&name, no_cache, force, asked).await,
            Err(error) => Err(error.into()),
        },
        Command::Logins { action } => logins(action).await,
        Command::Settings { key, value, unset } => change_settings(key, value, unset).await,
        Command::Ls => ls().await,
        Command::Serve { port, otlp } => serve(port, otlp.as_deref()).await,
        Command::Use { name } => use_workspace(&name).await,
        Command::Rm {
            name,
            force,
            claude_data,
        } => rm(&name, force, claude_data).await,
        Command::ClaudeData { action } => claude_data(action).await,
        Command::Stop { name, force } => stop(&name, force).await,
        Command::Kill {
            id,
            container,
            signal,
        } => kill(id, container.as_deref(), &signal).await,
        Command::Ping { container } => ping(container.as_deref()).await,
        Command::RestartServer { container } => restart(container.as_deref()).await,
        Command::Forward {
            container,
            host_ports,
        } => forward(container.as_deref(), &host_ports).await,
        Command::Daemon { action } => daemon_command(action).await,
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
        Command::Stats { container } => stats(container.as_deref()).await,
        Command::Task { label, container } => {
            let status = match task(label.as_deref(), container.as_deref()).await {
                Ok(status) => status,
                Err(error) => {
                    eprintln!("brood: {error}");
                    1
                }
            };
            std::process::exit(status);
        }
        Command::Launch { name, container } => {
            let status = match launch(name.as_deref(), container.as_deref()).await {
                Ok(status) => status,
                Err(error) => {
                    eprintln!("brood: {error}");
                    1
                }
            };
            std::process::exit(status);
        }
        Command::Attach {
            id,
            watch,
            container,
        } => {
            let status = match attach(container.as_deref(), id, watch).await {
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
            // The shell starts in the Workspace's folder, the container's working folder.
            let opened = async {
                let backend = DockerBackend::connect()?;
                let container =
                    workspace::resolve(&backend, container.as_deref(), &workspace::current_file()?)
                        .await?;
                let folder = backend.inspect(&container).await?.working_dir;
                shell(Some(&container), &[], &folder).await
            };
            let status = match opened.await {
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

/// Reads the settings, and names the keys of the file Brood does not know, once for each run
/// (API-settings-file-with-program-keys §6).
fn read_settings() -> Result<settings::Kept, settings::SettingsError> {
    let kept = settings::Kept::read(&|name| std::env::var(name).ok())?;
    for key in &kept.unknown {
        eprintln!("brood: the settings hold '{key}', which this brood does not know");
    }
    Ok(kept)
}

/// `brood logins`: changes the list of trusted sources (SEC-logins-host-or-none-chosen §11, §14).
async fn logins(action: LoginsAction) -> Done {
    let env = |name: &str| std::env::var(name).ok();
    match action {
        LoginsAction::Trust { source, choice } => {
            let logins = Logins::parse(&choice)?;
            settings::trust(&env, &source, Some(&logins))?;
            println!(
                "a new Workspace from a Git URL of {source} gets the logins '{choice}'; \
                 `brood settings` lists the trusted sources"
            );
        }
        LoginsAction::Untrust { source } => {
            settings::trust(&env, &source, None)?;
            println!("{source} is off the list of trusted sources");
        }
    }
    Ok(())
}

/// Asks `question` on the terminal; whether the answer is yes.
async fn confirmed(question: String) -> Result<bool, Box<dyn std::error::Error>> {
    eprint!("{question}");
    let answer = tokio::task::spawn_blocking(|| {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).map(|_| line)
    })
    .await??;
    Ok(yes(&answer))
}

/// Whether an answer to a question agrees; an empty one does not.
fn yes(answer: &str) -> bool {
    matches!(answer.trim(), "y" | "Y" | "yes")
}

/// What becomes of a Workspace's folder of Claude Code's data at its removal: the option's choice,
/// a keep where it has none or no terminal asks, or none yet where the terminal is to be asked
/// (OPS-claude-data-kept-per-workspace §10).
fn claude_data_choice(
    folder: bool,
    option: Option<ClaudeData>,
    terminal: bool,
) -> Option<ClaudeData> {
    match (folder, option) {
        (false, _) => Some(ClaudeData::Keep),
        (true, Some(choice)) => Some(choice),
        (true, None) if !terminal => Some(ClaudeData::Keep),
        (true, None) => None,
    }
}

/// `brood settings`: lists the settings, or changes one first
/// (API-settings-file-with-program-keys §7).
async fn change_settings(
    key: Option<String>,
    value: Option<String>,
    unset: Option<String>,
) -> Done {
    let env = |name: &str| std::env::var(name).ok();
    let change = match (key, value) {
        (Some(key), Some(value)) => {
            let value = settings::parse(&key, &value);
            Some((key, Some(value)))
        }
        _ => unset.map(|key| (key, None)),
    };
    if let Some(change) = change {
        let changes = [change];
        // A git profile a container names stays (SEC-git-config-in-a-volume §15): where the
        // change removes one, the engine is asked, and the change is made again.
        match settings::change_naming(&env, &changes, settings::Named::NotAsked) {
            Err(settings::SettingsError::AsksEngine(_)) => {
                let named = match DockerBackend::connect() {
                    Ok(backend) => brood_core::git_config::profiles_named(&backend)
                        .await
                        .map_err(|e| e.to_string()),
                    Err(e) => Err(e.to_string()),
                };
                let named = named.map_or_else(settings::Named::Failed, settings::Named::Asked);
                settings::change_naming(&env, &changes, named)?;
            }
            done => {
                done?;
            }
        }
    }
    let listed = read_settings()?.list(&env);
    let text = |value: &serde_json::Value| match value.as_str() {
        Some(text) => text.to_string(),
        None if value.is_null() => "-".into(),
        None => value.to_string(),
    };
    let values: Vec<String> = listed.iter().map(|s| text(&s.value)).collect();
    let keys = listed.iter().map(|s| s.key.len()).max().unwrap_or(0);
    let width = values.iter().map(String::len).max().unwrap_or(0).max(5);
    println!("{:keys$}  {:width$}  FROM", "KEY", "VALUE");
    for (setting, value) in listed.iter().zip(&values) {
        println!("{:keys$}  {value:width$}  {}", setting.key, setting.from);
    }
    Ok(())
}

async fn up(source: &str, options: start_steps::Options) -> Done {
    let env = |name: &str| std::env::var(name).ok();
    let kept = read_settings()?;
    // `start` connects to the engine only after the checks that need none, so that a refused
    // definition starts nothing (API-definition-subset-grown-by-adrs §9,
    // SEC-logins-host-or-none-chosen §3, SEC-engine-socket-kept-out §3).
    let mut connected = None;
    let slot = &mut connected;
    let connect = move || {
        // Moved, not reborrowed: the backend outlives the call that connects it.
        let slot = slot;
        Ok(&*slot.insert(DockerBackend::connect()?))
    };
    let host_user = brood_core::git::host_user();
    let of = start_steps::Of::Source(source);
    let started =
        start_steps::start(connect, &kept, of, options, &host_user, &env, &show_phase).await?;
    let backend = connected.expect("a started Workspace has connected to the engine");
    ready(&backend, &started).await
}

/// Replaces the container of the Workspace `name`, after asking where Sessions run in it
/// (API-workspace-rebuilt-from-its-definition).
async fn rebuild(name: &str, no_cache: bool, force: bool, options: start_steps::Options) -> Done {
    let env = |name: &str| std::env::var(name).ok();
    let backend = DockerBackend::connect()?;
    let found = workspace::find(&backend, name).await?;
    agreed(&found, force, "rebuild", "rebuilds", "Rebuild").await?;
    let kept = read_settings()?;
    let host_user = brood_core::git::host_user();
    let of = start_steps::Of::Rebuild {
        found: &found,
        no_cache,
    };
    let connect = || Ok(&backend);
    let started =
        start_steps::start(connect, &kept, of, options, &host_user, &env, &show_phase).await?;
    ready(&backend, &started).await
}

/// Prints a phase of a start as it begins.
fn show_phase(phase: phases::Phase) {
    match (&phase, phase.detail()) {
        // A command's output goes out as it came.
        (phases::Phase::Output(text), _) => eprint!("{text}"),
        (_, Some(detail)) => eprintln!("brood: {} {detail}", phase.key()),
        (_, None) => eprintln!("brood: {}", phase.key()),
    }
}

/// Makes the Workspace that `started` holds ready, and prints what it is.
async fn ready(backend: &DockerBackend, started: &start_steps::Started) -> Done {
    let (up, wanted) = (&started.up, Wanted::of(started));
    let env = |name: &str| std::env::var(name).ok();
    let notice = |key: &'static str, detail: Option<&str>| match detail {
        Some(detail) => eprintln!("brood: {key} {detail}"),
        None => eprintln!("brood: {key}"),
    };
    let ready =
        brood_api::after_start::run(backend, up, &servers()?, wanted, &env, &notice, &show_phase)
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
    start_daemon().await;
    Ok(())
}

/// Starts `brood daemon` where none runs, so that the forwards outlive brood; a daemon that does
/// not start is named, and fails nothing (API-daemon-exposes-app-ports §10).
async fn start_daemon() -> Option<daemon::Status> {
    let started = match daemon::dir() {
        Ok(dir) => daemon::ensure(&dir).await,
        Err(e) => Err(e),
    };
    match started {
        Ok((status, true)) => {
            eprintln!(
                "brood: brood daemon (pid {}) holds the forwards; `brood daemon status` lists them",
                status.pid
            );
            Some(status)
        }
        Ok((status, false)) => Some(status),
        Err(e) => {
            eprintln!("brood: {e}");
            None
        }
    }
}

/// `brood daemon`: holds the forwards in the foreground, or tells of the daemon that runs, or
/// stops it (API-daemon-exposes-app-ports §10, §11).
async fn daemon_command(action: Option<DaemonAction>) -> Done {
    let dir = daemon::dir()?;
    match action {
        None => {
            let holder = brood_api::Holder::new(DockerBackend::connect()?, servers()?);
            eprintln!(
                "brood daemon: pid {}, socket {}",
                std::process::id(),
                dir.join(daemon::SOCKET).display()
            );
            if !daemon::run(&dir, holder).await? {
                let pid = daemon::status(&dir).await.map(|s| s.pid.to_string());
                return Err(format!(
                    "another brood daemon runs (pid {}); `brood daemon stop` ends it",
                    pid.as_deref().unwrap_or("unknown")
                )
                .into());
            }
            eprintln!("brood daemon: stopped; its forwards are closed");
            Ok(())
        }
        Some(DaemonAction::Status) => {
            let status = daemon::status(&dir)
                .await
                .ok_or("no brood daemon runs; `brood up` or `brood forward` starts one")?;
            println!(
                "brood daemon {}: pid {}, socket {}",
                status.version,
                status.pid,
                dir.join(daemon::SOCKET).display()
            );
            let mut names: Vec<&String> = status.forwards.keys().collect();
            names.sort();
            for name in names {
                for forward in &status.forwards[name] {
                    println!("{name}: {}", brood_api::describe(forward));
                }
            }
            Ok(())
        }
        Some(DaemonAction::Stop) => {
            match daemon::stop(&dir).await {
                Some(status) => println!("stopped brood daemon (pid {})", status.pid),
                None => println!("no brood daemon runs"),
            }
            Ok(())
        }
    }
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

/// Listens on `port`; without one, on the port that `file` keeps from the last `brood serve`, so
/// that a browser finds the page's storage again, which it keeps per port. Where that port is
/// taken, or the file holds none, the system picks one. The port is then kept in `file`, and a
/// file that cannot be written is only named.
/// The file `brood serve` keeps its port in for the next start, in Brood's state folder; `None`
/// where the host names no state folder (SEC-home-via-workspace-and-logins §2).
fn port_file(env: &dyn Fn(&str) -> Option<String>) -> Option<std::path::PathBuf> {
    brood_core::display::state_dir(env).map(|state| state.join("serve-port"))
}

/// Listens on `port`; without one, on the port that `file` keeps from the last `brood serve`, so
/// that a browser finds the page's storage again, which it keeps per port. Where that port is
/// taken, or the file holds none, the system picks one. The port is then kept in `file`, and a
/// file that cannot be written is only named.
async fn listen(
    port: Option<u16>,
    file: Option<&std::path::Path>,
) -> std::io::Result<tokio::net::TcpListener> {
    let last = || std::fs::read_to_string(file?).ok()?.trim().parse().ok();
    let listener = match (port, last()) {
        (Some(port), _) => brood_api::bind(port).await?,
        (None, Some(last)) => match brood_api::bind(last).await {
            Ok(listener) => listener,
            Err(_) => brood_api::bind(0).await?,
        },
        (None, None) => brood_api::bind(0).await?,
    };
    let bound = listener.local_addr()?.port();
    let Some(file) = file else {
        eprintln!(
            "brood serve: keeps no port for the next start, since HOME is no absolute path and \
             XDG_STATE_HOME names none; it listens on {bound}"
        );
        return Ok(listener);
    };
    let kept = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(file, format!("{bound}\n")));
    if let Err(e) = kept {
        eprintln!(
            "brood serve: cannot keep the port for the next start in {}: {e}",
            file.display()
        );
    }
    Ok(listener)
}

async fn serve(port: Option<u16>, otlp: Option<&str>) -> Done {
    use brood_api::telemetry::{self, Severity};
    // A collector named wrongly ends serve before it listens; one out of reach never does
    // (OPS-one-collector-shown-per-signal §1, §4).
    let env = |name: &str| std::env::var(name).ok();
    let collector =
        telemetry::collector(&read_settings()?, otlp, &env).map_err(|e| format!("serve: {e}"))?;
    let exported = std::sync::Arc::new(telemetry::Telemetry::default());
    exported.turn(collector.clone())?;
    let say = |severity: Severity, text: String| {
        if severity == Severity::Info {
            println!("{text}");
        } else {
            eprintln!("{text}");
        }
        exported.message(severity, &text);
    };
    let backend = DockerBackend::connect()?;
    let listener = listen(port, port_file(&env).as_deref()).await?;
    let token = brood_api::new_token()?;
    // The URL carries the token, which the collector does not get.
    println!("brood serve: open {}", brood_api::url(&listener, &token)?);
    say(
        Severity::Info,
        format!("brood serve: listens on {}", listener.local_addr()?),
    );
    say(
        Severity::Info,
        "brood serve: the token is new at each start; stop with Ctrl-C".into(),
    );
    if let Some(collector) = &collector {
        // Over gRPC, the signals share one URL.
        let mut to: Vec<_> = [&collector.traces, &collector.metrics, &collector.logs]
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        to.dedup();
        say(
            Severity::Info,
            format!(
                "brood serve: sends telemetry over {} to {}",
                collector.protocol,
                to.join(", ")
            ),
        );
    }
    let mut settings = brood_api::Settings::new(servers()?, token);
    settings.telemetry = exported.clone();
    settings.otlp = otlp.map(String::from);
    // The daemon alone holds the forwards, started where none runs, and serve shows them. Where
    // none runs, serve holds none and shows none, until one starts
    // (API-daemon-exposes-app-ports §9, §11).
    let held = start_daemon().await.is_some();
    // Caught from before the next line on, so that a Ctrl-C right after it ends serve in order.
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    if held {
        say(
            Severity::Info,
            "brood serve: brood daemon holds the forwards".into(),
        );
    } else {
        say(
            Severity::Warn,
            "brood serve: no brood daemon runs, so no port is forwarded".into(),
        );
    }
    let dir = daemon::dir().ok();
    settings.daemon_pid = std::sync::Arc::new({
        let dir = dir.clone();
        move || {
            let dir = dir.clone();
            Box::pin(async move { daemon::status(&dir?).await.map(|s| s.pid) })
        }
    });
    let source: brood_api::ForwardSource = Box::new(move || {
        let dir = dir.clone();
        Box::pin(async move { daemon::status(&dir?).await.map(|s| s.forwards) })
    });
    tokio::select! {
        served = brood_api::serve(listener, backend, settings, source) => served?,
        _ = interrupt.recv() => {
            say(Severity::Info, "brood serve: stopped".into());
            // A second Ctrl-C waits for no answer of the engine.
            tokio::select! {
                lines = left_running() => lines.iter().for_each(|line| println!("{line}")),
                _ = interrupt.recv() => {}
            }
        }
    }
    // The last export is sent, waited for at most 2 seconds.
    exported.shutdown().await;
    Ok(())
}

/// How long `brood serve` waits at its end for the engine and the daemon to say what runs on.
const LEFT_WAIT: Duration = Duration::from_secs(2);

/// What runs on once `brood serve` ended, and the command that ends each: the Workspaces with their
/// Sessions (G-18), and the daemon with the forwards (G-25).
async fn left_running() -> Vec<String> {
    let workspaces = async {
        let backend = DockerBackend::connect().ok()?;
        let listed = workspace::list(&backend).await.ok()?;
        Some(
            listed
                .into_iter()
                .filter(|w| matches!(w.state.as_str(), "running" | "paused"))
                .map(|w| w.name)
                .collect::<Vec<_>>(),
        )
    };
    let daemon = async { daemon::status(&daemon::dir().ok()?).await.map(|s| s.pid) };
    let (workspaces, daemon) = tokio::join!(
        tokio::time::timeout(LEFT_WAIT, workspaces),
        tokio::time::timeout(LEFT_WAIT, daemon)
    );
    left_lines(workspaces.ok().flatten().as_deref(), daemon.ok().flatten())
}

/// The lines of `left_running`, for the running and paused Workspaces, or `None` where the engine
/// did not name them, and the daemon's process id. None where nothing runs on.
fn left_lines(workspaces: Option<&[String]>, daemon: Option<u32>) -> Vec<String> {
    let mut lines = Vec::new();
    match workspaces {
        Some(names) => lines.extend(names.iter().map(|name| {
            format!("  Workspace {name} with its Sessions; `brood stop {name}` stops it")
        })),
        None => lines.push(
            "  any Workspace that ran, which the engine did not name; `brood ls` lists them".into(),
        ),
    }
    if let Some(pid) = daemon {
        lines.push(format!(
            "  brood daemon (pid {pid}) with the forwards; `brood daemon stop` ends it"
        ));
    }
    if !lines.is_empty() {
        lines.insert(0, "brood serve: these run on without it:".into());
    }
    lines
}

/// Shows the forwards the daemon holds of a Workspace, starting the daemon where none runs. It
/// holds no forward itself (API-daemon-exposes-app-ports §9, §10, §11); with `host_ports`, it
/// holds those host ports while it runs (SEC-host-ports-allowed-per-start §3).
async fn forward(given: Option<&str>, host_ports: &[u16]) -> Done {
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let info = backend.inspect(&container).await?;
    let workspace = workspace::list(&backend)
        .await?
        .into_iter()
        .find(|w| w.container.starts_with(&container))
        .ok_or_else(|| {
            format!(
                "'{}' is no Workspace brood started; brood forwards only those",
                given.unwrap_or(&container)
            )
        })?;
    if workspace.state != "running" {
        return Err(format!("'{}' is not running; `brood up` starts it", workspace.name).into());
    }
    if start_daemon().await.is_none() {
        return Err("no brood daemon runs, so no port is forwarded".into());
    }
    if host_ports.is_empty() {
        return show_forwards(&backend, &workspace.name, &info.ports_attributes).await;
    }
    // The host's ports the Workspace reaches are held by this command, until it ends
    // (SEC-host-ports-allowed-per-start §3). A port where the container engine answers
    // ends it with that error (SEC-host-ports-allowed-per-start §6).
    let (_, connection) = session::connect(Some(&workspace.container)).await?;
    let mut reaching = tokio::task::JoinSet::new();
    for &port in host_ports {
        let connection = connection.clone_handle();
        reaching.spawn(async move {
            let opened = || {
                println!(
                    "the Workspace reaches this host's 127.0.0.1:{port} as localhost:{port} until \
                     Ctrl-C"
                )
            };
            let failed = move |e: String| eprintln!("brood forward: {e}");
            brood_client::forward::reach_host(&connection, port, opened, failed)
                .await
                .map_err(|e| format!("host port {port}: {e}"))
        });
    }
    // The first host port that cannot be reached ends the command with its error.
    let failed = async {
        while let Some(ended) = reaching.join_next().await {
            if let Ok(Err(e)) = ended {
                return e;
            }
        }
        std::future::pending().await
    };
    tokio::select! {
        shown = show_forwards(&backend, &workspace.name, &info.ports_attributes) => shown,
        e = failed => Err(e.into()),
        _ = tokio::signal::ctrl_c() => Ok(()),
    }
}

/// Prints the forwards of the Workspace `name` as the daemon holds them, each once, and each found
/// port that closes, until the Workspace stopped and the daemon closed its ports
/// (API-daemon-exposes-app-ports §11).
async fn show_forwards(
    backend: &DockerBackend,
    name: &str,
    attributes: &brood_core::PortsAttributes,
) -> Done {
    let dir = daemon::dir()?;
    eprintln!("brood forward: brood daemon holds the forwards, and keeps them after Ctrl-C");
    let mut shown: Vec<brood_api::ForwardView> = Vec::new();
    loop {
        let status = daemon::status(&dir)
            .await
            .ok_or("brood daemon ended; the forwards it held are closed")?;
        let now = status.forwards.get(name).cloned().unwrap_or_default();
        for forward in now.iter().filter(|f| !shown.contains(f)) {
            let silent = forward.found
                && brood_api::forward_rule(&attributes.of(forward.port)).auto
                    == brood_client::forward::Auto::Silent;
            if forward.error.is_some() {
                eprintln!("brood forward: {}", brood_api::describe(forward));
            } else if !silent {
                println!("{}", brood_api::describe(forward));
            }
        }
        for gone in shown.iter().filter(|f| {
            f.found
                && !now
                    .iter()
                    .any(|n| n.port == f.port && n.protocol == f.protocol)
        }) {
            println!(
                "port {} no longer listens in the Workspace; its forward closed",
                gone.port
            );
        }
        shown = now;
        let running = workspace::list(backend)
            .await?
            .iter()
            .any(|w| w.name == name && w.state == "running");
        if !running && shown.is_empty() {
            println!("brood forward: the Workspace stopped; its ports are closed");
            return Ok(());
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Ends the Session `id` by a signal to its process group (G-22).
async fn kill(id: u64, given: Option<&str>, signal: &str) -> Done {
    let number = session::signal_number(signal)?;
    let (_, mut connection) = session::connect(given).await?;
    connection.kill(id, number).await?;
    println!("sent {} to Session {id}", signal.to_uppercase());
    Ok(())
}

/// Removes the Workspace `name`, after asking where Sessions run in it (G-16), and its folder of
/// Claude Code's data where `claude_data`, or the answer on a terminal, says so; the folder goes
/// after the container (OPS-claude-data-kept-per-workspace §10).
async fn rm(name: &str, force: bool, claude_data: Option<ClaudeData>) -> Done {
    let backend = DockerBackend::connect()?;
    let found = workspace::find(&backend, name).await?;
    agreed(&found, force, "rm", "removes", "Remove").await?;
    let folder = found.claude_data.clone().filter(|f| !f.is_empty());
    let terminal = rustix::termios::isatty(std::io::stdin());
    let choice = match claude_data_choice(folder.is_some(), claude_data, terminal) {
        Some(choice) => choice,
        None => {
            let folder = folder.as_deref().unwrap_or_default();
            // Without Claude Code's login, they lie in the Workspace's volume (§8).
            let volumes = backend.volumes().await?;
            let at = match brood_core::own_volume::Kind::ClaudeData.has_own(&volumes, name) {
                true => {
                    let volume = brood_core::own_volume::Kind::ClaudeData.volume(name);
                    format!("{folder} and the volume {volume}")
                }
                false => folder.to_string(),
            };
            let question = format!(
                "Remove the conversations and memory of Claude Code of '{name}' in {at} too? \
                 [y/N] "
            );
            match confirmed(question).await? {
                true => ClaudeData::Remove,
                false => ClaudeData::Keep,
            }
        }
    };
    let env = |name: &str| std::env::var(name).ok();
    let remove_data = matches!(choice, ClaudeData::Remove);
    let removed = match removal::workspace(&backend, name, remove_data, &env).await {
        Ok(removed) => removed,
        // What went is said before the error, which names it too (ARC-start-removal-steps-shared
        // §6.6).
        Err(removal::Failed::Data(left)) => {
            said_removed(&left.workspace, &left.git_volume);
            return Err(removal::Failed::Data(left).into());
        }
        Err(e) => return Err(e.into()),
    };
    said_removed(&removed.workspace, &removed.git_volume);
    match removed.claude_data {
        None => {}
        Some(removal::DataGone::Kept(folder)) => println!(
            "its data of Claude Code stays in {folder}; `brood claude-data rm {name}` removes it"
        ),
        Some(removal::DataGone::Removed { folder, volume }) => {
            if let Some(volume) = volume {
                println!("removed its data of Claude Code in the volume {volume}");
            }
            match folder {
                Some(gone) => {
                    println!("removed its data of Claude Code in {}", gone.display())
                }
                None => println!(
                    "{} has no record of brood's beside it, or is gone; anything there stays",
                    removed.workspace.claude_data.unwrap_or_default()
                ),
            }
        }
    }
    Ok(())
}

/// The lines of a removal of the Workspace `removed`: its container, and its volume of git's
/// configuration, whose fault is said and stops nothing (SEC-git-config-in-a-volume §14).
fn said_removed(removed: &workspace::Workspace, git_volume: &brood_core::git_config::VolumeGone) {
    println!(
        "removed workspace {} (container {}); {} stays",
        removed.name,
        workspace::short(&removed.container),
        removed.source
    );
    if let Some(line) = git_volume.said() {
        println!("{line}");
    }
}

/// `brood claude-data`: lists the folders of Claude Code's data, or removes one whose Workspace is
/// gone (OPS-claude-data-kept-per-workspace §11).
async fn claude_data(action: ClaudeDataAction) -> Done {
    let env = |name: &str| std::env::var(name).ok();
    let data = settings::Kept::read(&env)?.claude_data_folder(&env)?;
    let backend = DockerBackend::connect()?;
    match action {
        ClaudeDataAction::Ls => {
            let workspaces = workspace::list(&backend).await?;
            let volumes = backend.volumes().await?;
            let sizes = backend.volume_sizes().await?;
            let kept = brood_core::claude_data::list(&data, &workspaces, &volumes, Some(&sizes))?;
            if kept.is_empty() {
                println!("no folder of Claude Code's data in {}", data.display());
                return Ok(());
            }
            println!("{:<24} {:<10} {:<24} SOURCE", "NAME", "SIZE", "WORKSPACE");
            for folder in kept {
                println!(
                    "{:<24} {:<10} {:<24} {}",
                    folder.name,
                    bytes(folder.size),
                    folder.workspace.as_deref().unwrap_or("-"),
                    folder.source.as_deref().unwrap_or("-")
                );
            }
        }
        ClaudeDataAction::Rm { name } => match removal::kept(&backend, &data, &name).await? {
            removal::KeptGone {
                folder: Some(folder),
                ..
            } => println!("removed {}", folder.display()),
            removal::KeptGone { volume, .. } => {
                println!("removed the volume {}", volume.unwrap_or_default())
            }
        },
    }
    Ok(())
}

/// Stops the Workspace `name` and keeps its container, after asking where Sessions run in it, as
/// `rm` does.
async fn stop(name: &str, force: bool) -> Done {
    let backend = DockerBackend::connect()?;
    let found = workspace::find(&backend, name).await?;
    agreed(&found, force, "stop", "stops", "Stop").await?;
    if workspace::stop(&backend, &found).await? {
        println!(
            "stopped workspace {name} (container {}); `brood up {}` starts it again",
            workspace::short(&found.container),
            found.source
        );
    } else {
        println!("workspace {name} does not run; it is {}", found.state);
    }
    Ok(())
}

/// Lets `brood <command>` end the Sessions of a Workspace: at once where none runs or `force`
/// says so, after a question on a terminal, and never elsewhere. `does` and `ask` say in words what
/// it does (ARC-start-removal-steps-shared §4).
async fn agreed(
    found: &workspace::Workspace,
    force: bool,
    command: &str,
    does: &str,
    ask: &str,
) -> Done {
    let name = &found.name;
    let open = async {
        let opened = session::connect(Some(&found.container)).await;
        opened.map(|(_, connection)| connection)
    };
    let list = || brood_client::running_sessions(open);
    let running = brood_core::ending::sessions(found, force, list)
        .await
        .map_err(|why| format!("{why}; `--force` {does} it anyway"))?;
    if running.is_empty() {
        return Ok(());
    }
    eprintln!("Sessions run in '{name}':");
    for info in &running {
        eprintln!("  {}  {}  {}", info.id, info.kind, session::command(info));
    }
    if !rustix::termios::isatty(std::io::stdin()) {
        return Err(format!(
            "'{name}' keeps running; `brood {command} {name} --force` {does} it with them"
        )
        .into());
    }
    if !confirmed(format!("{ask} '{name}' with them? [y/N] ")).await? {
        return Err(format!("'{name}' keeps running").into());
    }
    Ok(())
}

async fn use_workspace(name: &str) -> Done {
    let backend = DockerBackend::connect()?;
    let chosen = workspace::use_workspace(&backend, name, &workspace::current_file()?).await?;
    println!("current workspace: {} ({})", chosen.name, chosen.state);
    Ok(())
}

/// The container a command acts on: the Workspace's of the name given, else the container given,
/// else the current Workspace's (`workspace::resolve`).
async fn target(
    backend: &DockerBackend,
    given: Option<&str>,
) -> Result<String, Box<dyn std::error::Error>> {
    Ok(workspace::resolve(backend, given, &workspace::current_file()?).await?)
}

async fn ping(given: Option<&str>) -> Done {
    let started = Instant::now();
    let (_, connection) = session::connect(given).await?;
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
/// starts the one of this brood (API-server-relay-and-listen-ports §9).
async fn restart(given: Option<&str>) -> Done {
    let backend = DockerBackend::connect()?;
    let container = target(&backend, given).await?;
    let servers = servers()?;
    let tunnel = open_tunnel(&backend, &container, &servers).await?;
    let hello = tokio::time::timeout(Duration::from_secs(10), Connection::connect(tunnel))
        .await
        .unwrap_or(Err(ClientError::Closed));
    let (version, protocol, sessions) = match hello {
        Ok(mut connection) => {
            // The Sessions this ends, by name (API-server-relay-and-listen-ports §9).
            let listed = tokio::time::timeout(Duration::from_secs(10), connection.sessions())
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default();
            for info in listed.iter().filter(|info| info.exit.is_none()) {
                println!(
                    "ending Session {} ({}): {}",
                    info.id,
                    info.kind,
                    session::command(info)
                );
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
            restart_server(&backend, &container, &servers).await?;
            return started(&backend, &container, &servers).await;
        }
    };
    println!("ending brood-server {version} (protocol {protocol}) and its {sessions} Session(s)");
    restart_server(&backend, &container, &servers).await?;
    started(&backend, &container, &servers).await
}

/// Starts the Brood Server of this brood by a tunnel, and names it.
async fn started(backend: &DockerBackend, container: &str, servers: &brood_core::Servers) -> Done {
    let tunnel = open_tunnel(backend, container, servers).await?;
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
/// (API-sessions-resume-where-stopped §9).
async fn exec(
    given: Option<&str>,
    command: &[String],
    login: bool,
    cwd: &str,
    input: bool,
) -> Result<i32, Box<dyn std::error::Error>> {
    let (container, mut connection) = session::connect(given).await?;
    let process = connection.run_session(command, &[], cwd, login).await?;
    drive_command(&container, process, false, input, true).await
}

/// The Workspace's folder, its tasks and launch configurations, and the connection that reads
/// them (API-vscode-runs-with-aliases §1).
async fn runnables_of(
    given: Option<&str>,
) -> Result<(String, Connection, String, brood_core::vscode::Runnables), Box<dyn std::error::Error>>
{
    let backend = DockerBackend::connect()?;
    let (container, mut connection) = session::connect(given).await?;
    let folder = backend.inspect(&container).await?.working_dir;
    let runnables = brood_api::run::load(&mut connection, &folder).await?;
    Ok((container, connection, folder, runnables))
}

/// `brood task [<label>]`: lists the tasks, or runs one after what it depends on.
async fn task(label: Option<&str>, given: Option<&str>) -> Result<i32, Box<dyn std::error::Error>> {
    let (container, mut connection, folder, runnables) = runnables_of(given).await?;
    let Some(label) = label else {
        run::list_tasks(&runnables);
        return Ok(0);
    };
    let env = brood_api::run::environment(&mut connection, &folder).await?;
    let mut values = run::values(&folder, env, &runnables);
    let started = brood_api::run::dispatch(
        &connection,
        &runnables,
        brood_api::run::Target::Task(label),
        true,
        &mut values,
        &run::Terminal,
        &brood_core::opener::host(),
    )
    .await?;
    // A background task runs on as its Session; any other is run attached here.
    let Some((main, _)) = started.attach else {
        for id in started.sessions {
            eprintln!(
                "brood: '{label}' runs on as Session {id}; `brood attach {id}` attaches to it"
            );
        }
        return Ok(0);
    };
    let process = connection
        .run_session(&main.argv, &main.env, &main.cwd, true)
        .await?;
    drive_command(&container, process, false, true, true).await
}

/// `brood launch [<name>]`: lists the configurations, or runs one after its `preLaunchTask`,
/// opening the host's browser where its `serverReadyAction` asks. A compound starts each of its
/// configurations as a Session that runs on.
async fn launch(
    name: Option<&str>,
    given: Option<&str>,
) -> Result<i32, Box<dyn std::error::Error>> {
    let (container, mut connection, folder, runnables) = runnables_of(given).await?;
    let Some(name) = name else {
        run::list_launches(&runnables);
        return Ok(0);
    };
    let env = brood_api::run::environment(&mut connection, &folder).await?;
    let mut values = run::values(&folder, env, &runnables);
    let opener = brood_core::opener::host();
    let target = if runnables.compounds.iter().any(|c| c.name == name) {
        brood_api::run::Target::Compound(name)
    } else {
        brood_api::run::Target::Launch(name)
    };
    let started = brood_api::run::dispatch(
        &connection,
        &runnables,
        target,
        true,
        &mut values,
        &run::Terminal,
        &opener,
    )
    .await?;
    // A compound ran detached and was waited for; a URL opened, or a type was not run.
    let Some((main, ready)) = started.attach else {
        return Ok(0);
    };
    let process = connection
        .run_session(&main.argv, &main.env, &main.cwd, true)
        .await?;
    use session::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
    let signals = session::signals(&[SIGINT, SIGTERM, SIGHUP, SIGQUIT])?;
    // The URL opens once, at the first line of either stream that names it.
    let watch = run::Watch::shared(ready, opener);
    let watching = |inner, error| run::Watching {
        inner,
        error,
        watch: watch.clone(),
    };
    session::drive_process(
        process,
        false,
        Some(tokio::io::stdin()),
        true,
        session::Outputs {
            output: watching(
                Box::pin(tokio::io::stdout())
                    as std::pin::Pin<Box<dyn tokio::io::AsyncWrite + Send>>,
                false,
            ),
            errors: watching(Box::pin(tokio::io::stderr()), true),
            notes: std::io::stderr(),
        },
        signals,
        reconnect(&container),
    )
    .await
}

/// Opens a new tunnel to the Brood Server of `container`, as a Session's loop does after its
/// tunnel broke (API-sessions-resume-where-stopped §9).
fn reconnect(container: &str) -> session::Reattach {
    let container = container.to_string();
    session::Reattach::by(
        Box::new(move || {
            let container = container.clone();
            Box::pin(async move { Ok(session::connect(Some(&container)).await?.1) })
        }),
        session::REATTACH_WITHIN,
    )
}

/// Joins brood's own streams to a process Session. Ctrl-C reaches the command; `SIGTERM`,
/// `SIGHUP`, and `SIGQUIT` leave it.
async fn drive_command(
    container: &str,
    process: brood_client::Process,
    watch: bool,
    input: bool,
    close: bool,
) -> Result<i32, Box<dyn std::error::Error>> {
    use session::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
    let signals = session::signals(&[SIGINT, SIGTERM, SIGHUP, SIGQUIT])?;
    session::drive_process(
        process,
        watch,
        input.then(tokio::io::stdin),
        close,
        session::Outputs {
            output: tokio::io::stdout(),
            errors: tokio::io::stderr(),
            notes: std::io::stderr(),
        },
        signals,
        reconnect(container),
    )
    .await
}

/// Starts a terminal Session in the container given, or in the current Workspace's, and connects
/// the local terminal to it. Returns the shell's exit status, or a status of brood's own once
/// brood left it (API-sessions-resume-where-stopped §9). A `command` runs in the login shell in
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
async fn attach(
    given: Option<&str>,
    id: u64,
    watch: bool,
) -> Result<i32, Box<dyn std::error::Error>> {
    let (container, mut connection) = session::connect(given).await?;
    let kind = connection
        .sessions()
        .await?
        .into_iter()
        .find(|info| info.id == id)
        .map(|info| info.kind)
        .ok_or_else(|| format!("no Session {id}; `brood sessions` lists them"))?;
    if kind == "process" {
        if watch {
            let process = connection.watch_process(id).await?;
            return drive_command(&container, process, true, false, false).await;
        }
        let process = connection.attach_process(id).await?;
        // brood's input goes to the command, as for `brood exec`; its end leaves the command's
        // input open, so that `< /dev/null` closes it for no later client.
        drive_command(&container, process, false, true, false).await
    } else {
        drop(connection);
        let to = if watch {
            Attach::Watch(id)
        } else {
            Attach::Session(id)
        };
        terminal(Some(&container), to).await
    }
}

/// What a terminal connects to: a new Session, or one that runs.
enum Attach<'a> {
    Open { command: &'a [String], cwd: &'a str },
    Session(u64),
    Watch(u64),
}

/// Connects the local terminal to a terminal Session, until the shell ends, the user detaches,
/// another client takes it over, or brood leaves it.
async fn terminal(
    given: Option<&str>,
    attach: Attach<'_>,
) -> Result<i32, Box<dyn std::error::Error>> {
    use session::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
    use tokio::signal::unix::{SignalKind, signal};

    // Keys that cannot be read end brood before a Session opens.
    let keys = session::DetachKeys::chosen(DETACH_KEYS.get().and_then(|k| k.as_deref()))?;
    // Registered first, so that no resize between here and the open terminal is lost.
    let mut resized = signal(SignalKind::window_change())?;
    let (container, mut connection) = session::connect(given).await?;
    let terminal = match attach {
        Attach::Open { command, cwd } => {
            let term = std::env::var("TERM").unwrap_or_default();
            connection
                .terminal_running(&term, local_size(), command, cwd)
                .await?
        }
        Attach::Session(id) => connection.attach(id, local_size()).await?,
        Attach::Watch(id) => connection.watch(id, local_size()).await?,
    };
    let watch = matches!(attach, Attach::Watch(_));
    // Any end of brood but the shell's own leaves the Session, once one runs; before, a signal
    // ends brood as it would end any program.
    let signals = session::signals(&[SIGTERM, SIGHUP, SIGINT, SIGQUIT])?;
    let (resize, resizes) = tokio::sync::mpsc::channel(4);
    tokio::spawn(async move {
        while resized.recv().await.is_some() {
            if resize.send(local_size()).await.is_err() {
                break;
            }
        }
    });
    session::drive_terminal(
        terminal,
        session::Local {
            watch,
            size: local_size(),
            input: tokio::io::stdin(),
            keys,
            output: tokio::io::stdout(),
            guard: RawMode::enter(),
            notes: std::io::stderr(),
        },
        signals,
        resizes,
        reconnect(&container),
    )
    .await
}

/// `brood stats`: every running Workspace's use in a table, or one container's in full, with the
/// peaks its Brood Server reads (API-workspace-usage §4).
async fn stats(given: Option<&str>) -> Done {
    let backend = DockerBackend::connect()?;
    let Some(given) = given else {
        println!("  NAME                  CPU    MEMORY                  PIDS");
        for (w, counted) in brood_api::usage::of_all(&backend).await? {
            match counted {
                Ok(u) => println!(
                    "  {:<20}  {:>5}  {:<22}  {:>4}",
                    w.name,
                    percent(u.cpu_percent),
                    format!("{} / {}", bytes(u.memory), bytes(u.memory_limit)),
                    u.pids.map_or("-".into(), |p| p.to_string()),
                ),
                Err(e) => println!("  {:<20}  {e}", w.name),
            }
        }
        // Brood's own process on the host that runs on: the daemon, where one runs.
        let daemon = match daemon::dir() {
            Ok(dir) => daemon::status(&dir).await.map(|s| s.pid),
            Err(_) => None,
        };
        match daemon.and_then(brood_api::usage::process) {
            Some(p) => println!(
                "brood daemon (pid {}): {} memory, peak {}, {} cpu time",
                p.pid,
                bytes(p.memory),
                bytes(p.memory_peak),
                p.cpu_seconds.map_or("-".into(), |s| format!("{s:.1} s"))
            ),
            None => println!("brood daemon: none runs"),
        }
        return Ok(());
    };
    let (container, mut connection) = session::connect(Some(given)).await?;
    let u = backend.usage(&container).await?;
    let peaks = brood_api::usage::peaks(&mut connection).await;
    let count = |n: Option<u64>| n.map_or("-".into(), |n| n.to_string());
    println!("cpu:       {}", percent(u.cpu_percent));
    println!(
        "cpus:      {}",
        peaks
            .cpu_limit
            .map_or("no limit".into(), |c| format!("{c:.2} at most"))
    );
    println!(
        "cpu time:  {}",
        peaks
            .cpu_seconds
            .map_or("-".into(), |s| format!("{s:.1} s"))
    );
    println!(
        "memory:    {} of {}",
        bytes(u.memory),
        bytes(u.memory_limit)
    );
    println!("peak:      {}", bytes(peaks.memory));
    println!("pids:      {} (peak {})", count(u.pids), count(peaks.pids));
    println!("net:       {} in, {} out", bytes(u.net_rx), bytes(u.net_tx));
    println!(
        "block:     {} read, {} written",
        bytes(u.block_read),
        bytes(u.block_write)
    );
    if let Some(server) = &peaks.server {
        println!(
            "server:    brood-server (pid {}): {} memory, peak {}, {} cpu time",
            server.pid,
            bytes(server.memory),
            bytes(server.memory_peak),
            server
                .cpu_seconds
                .map_or("-".into(), |s| format!("{s:.1} s"))
        );
    }
    Ok(())
}

/// A share of CPU as `docker stats` shows it, or `-` where none was counted.
fn percent(share: Option<f64>) -> String {
    share.map_or("-".into(), |p| format!("{p:.1}%"))
}

/// A number of bytes in binary units, or `-` where none was counted.
fn bytes(count: Option<u64>) -> String {
    let Some(count) = count else {
        return "-".into();
    };
    let units = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = count as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{count} B")
    } else {
        format!("{value:.1} {}", units[unit])
    }
}

/// Prints the Sessions of the container given, or of the current Workspace's.
async fn sessions(given: Option<&str>) -> Done {
    let (_, mut connection) = session::connect(given).await?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    println!("  ID  KIND      STATE       ATTACHED  WATCHERS  STARTED  COMMAND");
    for info in connection.sessions().await? {
        let state = match info.exit {
            Some(exit) => format!("exited {}", exit.as_shell_status()),
            None => "running".into(),
        };
        let command = session::command(&info);
        println!(
            "{:>4}  {:<8}  {:<10}  {:<8}  {:>8}  {:>7}  {command}",
            info.id,
            info.kind,
            state,
            if info.attached { "yes" } else { "no" },
            info.watchers,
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
    /// The options that `brood up /src/alpha <args>` hands to `start_steps`.
    fn cli_options(args: &[&str]) -> brood_core::start_steps::Options {
        use clap::Parser;
        let args = [&["brood", "up", "/src/alpha"][..], args].concat();
        let super::Command::Up { into, options, .. } = super::Cli::parse_from(args).command else {
            panic!("brood up");
        };
        options.asked(into).unwrap()
    }

    /// Verifies: ARC-start-removal-steps-shared
    #[test]
    fn each_option_of_a_start_reaches_start_steps_alike_from_the_cli_and_the_api() {
        use serde_json::json;
        let cases: &[(&[&str], serde_json::Value)] = &[
            (&[], json!({})),
            (&["--into", "/clones"], json!({ "into": "/clones" })),
            (&["--into", ""], json!({ "into": "" })),
            (&["--claude"], json!({ "claude": true })),
            (&["--no-claude"], json!({ "claude": false })),
            (&["--gh"], json!({ "gh": true })),
            (&["--no-gh"], json!({ "gh": false })),
            (
                &["--allow-host-command"],
                json!({ "allowHostCommand": true }),
            ),
            (&["--logins", "host:gh"], json!({ "logins": "host:gh" })),
            (&["--logins", "none"], json!({ "logins": "none" })),
            (&["--share-logins"], json!({ "shareLogins": true })),
            (
                &["--logins", "host", "--share-logins"],
                json!({ "logins": "host", "shareLogins": true }),
            ),
            (&["--git", "none"], json!({ "git": "none" })),
            (&["--git", "work"], json!({ "git": "work" })),
            (&["--allow-host-ports"], json!({ "allowHostPorts": true })),
            (&["--allow-exposure"], json!({ "allowExposure": true })),
            (
                &["--allow-host-path", "/a", "--allow-host-path", "/b"],
                json!({ "allowHostPaths": ["/a", "/b"] }),
            ),
            (
                &["--allow-host-env", "TOKEN"],
                json!({ "allowHostEnv": ["TOKEN"] }),
            ),
            (&["--display"], json!({ "display": true })),
        ];
        for (args, body) in cases {
            let mut request = json!({ "source": "/src/alpha" });
            for (key, value) in body.as_object().unwrap() {
                request[key] = value.clone();
            }
            let api = brood_api::start_options(&request.to_string()).unwrap();
            assert_eq!(cli_options(args), api, "{args:?}");
        }
        // The pin of a host command is the API's answer to a refusal; the CLI has none (§6.4).
        let pinned = json!({ "source": "/src/alpha", "hostCommand": "make" }).to_string();
        let pinned = brood_api::start_options(&pinned).unwrap();
        assert_eq!(pinned.host_command.as_deref(), Some("make"));
    }

    /// Verifies: ARC-start-removal-steps-shared
    #[test]
    fn the_shared_logins_are_taken_beside_the_choice_host_as_the_api_takes_them() {
        use clap::Parser;
        for options in [
            &["--share-logins"][..],
            &["--logins", "host", "--share-logins"],
            &["--logins", "none", "--share-logins"],
        ] {
            let args = [&["brood", "up", "/src/alpha"][..], options].concat();
            let parsed = super::Cli::try_parse_from(args);
            assert!(parsed.is_ok(), "{options:?}: {:?}", parsed.err());
        }
    }

    use super::{ClaudeData, ago, claude_data_choice, left_lines, listen, port_file, yes};

    /// Verifies: OPS-claude-data-kept-per-workspace
    #[test]
    fn a_removal_keeps_claude_codes_data_unless_the_option_or_the_terminals_answer_says_remove() {
        use ClaudeData::{Keep, Remove};
        let cases = [
            (false, Some(Remove), true, Some(Keep)),
            (true, Some(Remove), true, Some(Remove)),
            (true, Some(Keep), true, Some(Keep)),
            (true, None, false, Some(Keep)),
            (true, None, true, None),
        ];
        for (folder, option, terminal, want) in cases {
            let got = claude_data_choice(folder, option, terminal);
            assert_eq!(got, want, "{folder} {option:?} {terminal}");
        }
        for (answer, agreed) in [("\n", false), ("", false), ("n\n", false), ("y\n", true)] {
            assert_eq!(yes(answer), agreed, "{answer:?}");
        }
    }

    /// A folder of the test's own, which is not there yet and goes with the test.
    struct Dir(std::path::PathBuf);

    impl Dir {
        fn new(case: &str) -> Self {
            let name = format!("brood-port-{case}-{}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }

        fn file(&self) -> std::path::PathBuf {
            self.0.join("brood/serve-port")
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The port `listen` took; it is free again once this returns.
    async fn port_of(port: Option<u16>, file: &std::path::Path) -> u16 {
        let listener = listen(port, Some(file)).await.unwrap();
        let address = listener.local_addr().unwrap();
        assert!(address.ip().is_loopback(), "{address}");
        address.port()
    }

    #[tokio::test]
    async fn serve_without_a_port_takes_the_last_one_again() {
        //! Verifies: API-ui-through-local-http-api
        let dir = Dir::new("again");
        let file = dir.file();
        // Below the ports a system picks, so that no other test is given it while it is free.
        let given = (0..10_000)
            .map(|i| 20_000 + (std::process::id() as u16 % 10_000 + i) % 10_000)
            .find(|port| std::net::TcpListener::bind(("127.0.0.1", *port)).is_ok())
            .unwrap();
        // One given holds, and is the last one from then on. A process that a test beside this one
        // starts has a copy of the listener for a moment, until it runs its program, so a port let
        // go may be taken a little longer.
        let mut again = false;
        for _ in 0..100 {
            if let Ok(listener) = listen(Some(given), Some(&file)).await {
                assert_eq!(listener.local_addr().unwrap().port(), given);
                drop(listener);
                again = port_of(None, &file).await == given && port_of(None, &file).await == given;
            }
            if again {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert!(again, "{given} was never taken again");
        // 0 asks the system for another.
        assert_ne!(port_of(Some(0), &file).await, given);
    }

    #[tokio::test]
    async fn serve_takes_another_port_where_the_last_is_taken_and_refuses_one_given() {
        //! Verifies: API-ui-through-local-http-api
        let dir = Dir::new("taken");
        let file = dir.file();
        let held = listen(None, Some(&file)).await.unwrap();
        let taken = held.local_addr().unwrap().port();
        let other = port_of(None, &file).await;
        assert_ne!(other, taken);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            format!("{other}\n")
        );
        let refused = listen(Some(taken), Some(&file)).await.unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::AddrInUse);
    }

    #[tokio::test]
    async fn serve_starts_where_the_kept_port_cannot_be_read_or_written() {
        //! Verifies: API-ui-through-local-http-api
        let dir = Dir::new("unreadable");
        let file = dir.file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        for content in ["", "no port", "70000", "-1"] {
            std::fs::write(&file, content).unwrap();
            assert_ne!(port_of(None, &file).await, 0, "{content:?}");
        }
        std::fs::write(&file, [0xff, 0xfe]).unwrap();
        assert_ne!(port_of(None, &file).await, 0);
        // A folder in its place is neither read nor written, also as root.
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert_ne!(port_of(None, &file).await, 0);
    }

    #[tokio::test]
    async fn serve_keeps_no_port_where_home_is_no_absolute_path() {
        //! Verifies: SEC-home-via-workspace-and-logins
        let env_of = |home: &'static str| move |n: &str| (n == "HOME").then(|| home.to_string());
        assert_eq!(
            port_file(&env_of("/home/me")),
            Some(std::path::PathBuf::from(
                "/home/me/.local/state/brood/serve-port"
            ))
        );
        for home in ["relative", ""] {
            assert_eq!(port_file(&env_of(home)), None, "{home:?}");
        }
        let listener = listen(None, None).await.unwrap();
        assert_ne!(listener.local_addr().unwrap().port(), 0);
    }

    #[test]
    fn a_span_shows_its_largest_unit() {
        assert_eq!(ago(42), "42s");
        assert_eq!(ago(300), "5m");
        assert_eq!(ago(3 * 3600 + 5), "3h");
        assert_eq!(ago(2 * 86_400), "2d");
    }

    #[test]
    fn serve_names_what_runs_on_and_how_to_end_it() {
        assert!(left_lines(Some(&[]), None).is_empty());
        let lines = left_lines(Some(&["hello".into()]), Some(4711)).join("\n");
        assert!(lines.contains("`brood stop hello`"), "{lines}");
        assert!(lines.contains("(pid 4711)"), "{lines}");
        assert!(lines.contains("`brood daemon stop`"), "{lines}");
        let unknown = left_lines(None, None).join("\n");
        assert!(unknown.contains("`brood ls`"), "{unknown}");
    }
}
