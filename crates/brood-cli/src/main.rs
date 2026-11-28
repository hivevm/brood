//! `brood`: runs many Dev Containers side by side and drives each through its Brood Server.

use std::process::ExitCode;
use std::time::Instant;

use brood_client::Session;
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
