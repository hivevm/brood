//! `brood`: runs many Dev Containers side by side and drives each through its Brood Server.

use std::process::ExitCode;
use std::time::Instant;

use brood_client::{Event, Session, Size};
use brood_core::{DockerBackend, open_tunnel, server_dir};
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
    /// Place the Brood Server into a running container and print what its Handshake reports.
    Ping {
        /// The name or id of a running container.
        container: String,
    },
    /// Open an interactive terminal: the container user's login shell. brood ends with the
    /// shell's exit status.
    Shell {
        /// The name or id of a running container.
        container: String,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Ping { container } => match ping(&container).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("brood: {error}");
                ExitCode::FAILURE
            }
        },
        Command::Shell { container } => {
            let status = match shell(&container).await {
                Ok(status) => status,
                Err(error) => {
                    eprintln!("brood: {error}");
                    1
                }
            };
            // The reader of standard input blocks in a thread the runtime would wait for.
            std::process::exit(status);
        }
    }
}

async fn ping(container: &str) -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let backend = DockerBackend::connect()?;
    let tunnel = open_tunnel(&backend, container, &server_dir()?).await?;
    let session = Session::connect(tunnel).await?;
    let hello = session.hello();
    println!("server:   brood-server {}", hello.server_version);
    println!("protocol: {}", hello.protocol_version);
    println!("os:       {}", hello.os);
    println!("user:     {}", hello.user);
    println!("time:     {} ms", started.elapsed().as_millis());
    Ok(())
}

/// Connects the local terminal to a shell in `container` and returns the shell's exit status.
async fn shell(container: &str) -> Result<i32, Box<dyn std::error::Error>> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    // Registered first, so that no resize between here and the open terminal is lost.
    let mut resized =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::window_change())?;
    let backend = DockerBackend::connect()?;
    let tunnel = open_tunnel(&backend, container, &server_dir()?).await?;
    let mut session = Session::connect(tunnel).await?;
    let term = std::env::var("TERM").unwrap_or_default();
    let mut terminal = session.terminal(&term, local_size()).await?;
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
