//! `brood task` and `brood launch`: a Workspace's VS Code tasks and launch configurations, run
//! attached as `brood exec` runs a command (API-vscode-runs-with-guessed-uri §7).

use std::future::Future;
use std::io::{BufRead, IsTerminal, Write};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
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

/// What the two streams of a launched program have shown: their lines, cut by the one splitter,
/// and the `ServerReady` that no line has matched yet.
pub(crate) struct Watch {
    ready: Option<run::ServerReady>,
    lines: brood_api::lines::Lines,
    opener: brood_core::opener::Opener,
}

impl Watch {
    /// A watch for `ready`, shared by the writers of both streams, that opens through `opener`.
    pub(crate) fn shared(
        ready: Option<run::ServerReady>,
        opener: brood_core::opener::Opener,
    ) -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self {
            ready,
            lines: Default::default(),
            opener,
        }))
    }

    /// The URL of the first line that `data` completes on its stream and `ready` matches, once,
    /// with the opener to open it by (API-vscode-runs-with-guessed-uri §5).
    fn saw(&mut self, data: &[u8], error: bool) -> Option<(String, brood_core::opener::Opener)> {
        let ready = self.ready.as_ref()?;
        let url = self
            .lines
            .push(data, error)
            .iter()
            .find_map(|l| ready.url(l))?;
        self.ready = None;
        Some((url, self.opener.clone()))
    }
}

/// Opens `url` through `opener`, which starts a process: the caller holds no lock of a `Watch`.
fn open(url: &str, opener: &brood_core::opener::Opener) {
    eprintln!("brood: opening {url}");
    if let Err(e) = opener(url) {
        eprintln!("brood: {e}");
    }
}

/// A writer that passes what it is given on, and shows it to the `Watch` as the stream `error`
/// names.
pub(crate) struct Watching<W> {
    pub(crate) inner: W,
    pub(crate) error: bool,
    pub(crate) watch: Arc<Mutex<Watch>>,
}

impl<W: AsyncWrite + Unpin> AsyncWrite for Watching<W> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let this = &mut *self;
        let written = Pin::new(&mut this.inner).poll_write(cx, buf);
        if let Poll::Ready(Ok(n)) = &written {
            // The lock is released at the end of this statement, before the opener runs.
            let seen = this.watch.lock().unwrap().saw(&buf[..*n], this.error);
            if let Some((url, opener)) = seen {
                open(&url, &opener);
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
