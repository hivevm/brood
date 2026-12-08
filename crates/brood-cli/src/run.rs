//! `brood task` and `brood launch`: a Workspace's VS Code tasks and launch configurations, run
//! attached as `brood exec` runs a command (API-vscode-tasks-and-launch-run §7).

use std::future::Future;
use std::io::{BufRead, IsTerminal, Write};
use std::pin::Pin;
use std::task::{Context, Poll};

use brood_api::run::{self, Report, Values};
use brood_core::vscode::{Input, Runnables};
use tokio::io::AsyncWrite;

/// brood's lines go to standard error; what runs first shows on brood's own streams.
pub(crate) struct Terminal;

impl Report for Terminal {
    fn note(&self, line: &str) {
        eprintln!("brood: {line}");
    }
    fn output(&self, data: &[u8], error: bool) {
        if error {
            let _ = std::io::stderr().write_all(data);
        } else {
            let _ = std::io::stdout().write_all(data);
            let _ = std::io::stdout().flush();
        }
    }
    fn told(&self, line: &str) {
        eprintln!("brood: {line}");
    }
    /// Ctrl-C ends the wait for a compound's servers and leaves them running.
    fn waiting(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        eprintln!("brood: waiting for the servers to be ready; Ctrl-C leaves them running");
        Box::pin(async {
            let _ = tokio::signal::ctrl_c().await;
        })
    }
}

/// Asks `input` on the terminal: its options by number for a `pickString`, its default where the
/// answer is empty. Without a terminal, its default is taken, or it is refused by name.
pub(crate) fn ask(input: &Input) -> Result<String, String> {
    let stdin = std::io::stdin();
    if !stdin.is_terminal() {
        return input.default.clone().ok_or_else(|| {
            format!(
                "the input '{}' is needed, and brood asks it on a terminal alone",
                input.id
            )
        });
    }
    let about = if input.description.is_empty() {
        input.id.clone()
    } else {
        input.description.clone()
    };
    for (n, option) in input.options.iter().enumerate() {
        eprintln!("  {}) {option}", n + 1);
    }
    let default = input
        .default
        .as_deref()
        .map(|d| format!(" [{d}]"))
        .unwrap_or_default();
    eprint!("{about}{default}: ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    // A read that blocks, on a worker of the runtime that may block.
    tokio::task::block_in_place(|| stdin.lock().read_line(&mut line)).map_err(|e| e.to_string())?;
    let line = line.trim().to_string();
    if line.is_empty() {
        return input
            .default
            .clone()
            .ok_or_else(|| format!("the input '{}' was left empty", input.id));
    }
    if !input.options.is_empty() {
        if let Some(option) = line
            .parse::<usize>()
            .ok()
            .and_then(|n| input.options.get(n.wrapping_sub(1)))
        {
            return Ok(option.clone());
        }
        if !input.options.contains(&line) {
            return Err(format!("'{line}' is none of the options of '{}'", input.id));
        }
    }
    Ok(line)
}

/// Prints the tasks of `runnables`, each with whether it runs in the background.
pub(crate) fn list_tasks(runnables: &Runnables) {
    if runnables.tasks.is_empty() {
        println!("no task in .vscode/tasks.json");
    }
    for task in &runnables.tasks {
        let about = match &task.kind {
            brood_core::vscode::TaskKind::Extension(kind) => {
                format!("  (type {kind}: an extension of VS Code runs it)")
            }
            _ if task.background => "  (background)".into(),
            _ => String::new(),
        };
        println!("{}{about}", task.label);
    }
}

/// Prints the launch configurations and compounds of `runnables`.
pub(crate) fn list_launches(runnables: &Runnables) {
    if runnables.launches.is_empty() && runnables.compounds.is_empty() {
        println!("no configuration in .vscode/launch.json");
    }
    for launch in &runnables.launches {
        let runs = if launch.kind == brood_core::vscode::LaunchKind::NotRun {
            "  (its preLaunchTask alone; brood runs no debugger)"
        } else {
            ""
        };
        println!("{}  [{}]{runs}", launch.name, launch.kind_name);
    }
    for compound in &runnables.compounds {
        println!(
            "{}  [compound: {}]",
            compound.name,
            compound.configurations.join(", ")
        );
    }
}

/// The values of the variables for the Workspace's `folder`, its inputs asked on the terminal.
pub(crate) fn values(
    folder: &str,
    env: std::collections::HashMap<String, String>,
    runnables: &Runnables,
) -> Values<'static> {
    Values::new(
        folder.to_string(),
        env,
        runnables.inputs.clone(),
        Default::default(),
        &ask,
    )
}

/// A writer that passes what it is given on, and opens the URL of the first line that
/// `ready` matches (API-vscode-tasks-and-launch-run §5).
pub(crate) struct Watching<W> {
    pub(crate) inner: W,
    pub(crate) ready: Option<run::ServerReady>,
    pub(crate) lines: brood_api::telemetry::Lines,
    pub(crate) opener: brood_core::opener::Opener,
}

impl<W: AsyncWrite + Unpin> AsyncWrite for Watching<W> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let this = &mut *self;
        let written = Pin::new(&mut this.inner).poll_write(cx, buf);
        if let (Poll::Ready(Ok(n)), Some(ready)) = (&written, &this.ready) {
            let url = this
                .lines
                .push(&buf[..*n])
                .iter()
                .find_map(|l| ready.url(l));
            if let Some(url) = url {
                if let Err(e) = (this.opener)(&url) {
                    eprintln!("brood: {e}");
                }
                this.ready = None;
            }
        }
        written
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}
