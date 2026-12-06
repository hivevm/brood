//! The steps after a start, for `brood up` and the API's start alike: the Brood Server placed
//! and its tunnel opened, Claude Code installed where the Workspace lacks it, and the lifecycle
//! commands run (ARC-start-steps-in-one-place).

use std::path::Path;

use brood_client::Connection;
use brood_client::claude::{self, ClaudeState};
use brood_core::workspace::{self, Phase, Up};
use brood_core::{Backend, open_tunnel};

use crate::lifecycle;

/// A Workspace ready for its user: its open connection, and what became of Claude Code, `None`
/// where the caller skipped it.
pub struct Ready {
    pub connection: Connection,
    pub claude: Option<ClaudeState>,
}

/// Places the Brood Server in the Workspace `up` started and opens its tunnel, installs Claude
/// Code where `with_claude` asks for it, and runs the create commands, marks them done, and runs
/// the start commands (SEC-lifecycle-and-host-commands §6). `notice` gets the keys `placing` and
/// `installing-claude` as each begins, `progress` the phases of the lifecycle commands. Claude
/// Code never ends it: the Workspace runs either way (OPS-claude-installed-by-official-installer).
pub async fn run<B: Backend>(
    backend: &B,
    up: &Up,
    server_dir: &Path,
    with_claude: bool,
    notice: &(dyn Fn(&'static str) + Send + Sync),
    progress: &(dyn Fn(Phase) + Send + Sync),
) -> Result<Ready, String> {
    notice("placing");
    let tunnel = open_tunnel(backend, &up.container, server_dir)
        .await
        .map_err(|e| e.to_string())?;
    let mut connection = Connection::connect(tunnel)
        .await
        .map_err(|e| e.to_string())?;
    let claude = if with_claude {
        Some(
            connection
                .ensure_claude(claude::INSTALLER, || notice("installing-claude"))
                .await,
        )
    } else {
        None
    };
    lifecycle::run(&mut connection, &up.create_commands, &up.folder, progress).await?;
    if !up.create_commands.is_empty() {
        workspace::mark_created(backend, &up.container)
            .await
            .map_err(|e| e.to_string())?;
    }
    lifecycle::run(&mut connection, &up.start_commands, &up.folder, progress).await?;
    Ok(Ready { connection, claude })
}
