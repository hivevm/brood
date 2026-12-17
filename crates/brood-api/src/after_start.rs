//! The steps after a start, for `brood up` and the API's start alike: the Brood Server placed
//! and its tunnel opened, Claude Code installed where the Workspace lacks it, and the lifecycle
//! commands run (ARC-start-steps-in-one-place).

use std::path::Path;

use brood_client::Connection;
use brood_client::claude::{self, ClaudeState};
use brood_core::claude_copy::Copies;
use brood_core::workspace::{self, Phase, Up};
use brood_core::{Backend, open_tunnel};

use crate::lifecycle;

/// A Workspace ready for its user: its open connection, and what became of Claude Code, `None`
/// where the caller skipped it.
pub struct Ready {
    pub connection: Connection,
    pub claude: Option<ClaudeState>,
}

/// Hears the key of each step as it begins, with a detail where there is one.
pub type Notice<'a> = &'a (dyn Fn(&'static str, Option<&str>) + Send + Sync);

/// How the Workspace holds Claude Code: `Present`, or what an install made of it, from the host's
/// copy, else with Anthropic's installer (OPS-claude-kept-on-host §1, §6, §8).
async fn provide_claude(
    connection: &mut Connection,
    copies: Result<Copies, String>,
    notice: Notice<'_>,
) -> ClaudeState {
    match connection.has_claude().await {
        Ok(true) => return ClaudeState::Present,
        Ok(false) => {}
        Err(e) => {
            return ClaudeState::Unavailable(format!("the Workspace could not be asked: {e}"));
        }
    }
    let why = match install_copy(connection, copies, notice).await {
        Ok(()) => return ClaudeState::Installed,
        Err(why) => why,
    };
    let detail = format!("with Anthropic's installer in the Workspace: {why}");
    installing(notice, Some(&detail));
    connection.install_claude(claude::INSTALLER).await
}

/// Tells that an install begins, the host's copy's or the installer's.
fn installing(notice: Notice<'_>, detail: Option<&str>) {
    notice("installing-claude", detail);
}

/// Installs the host's copy, loaded first where it is not current. The error says why it could not.
async fn install_copy(
    connection: &mut Connection,
    copies: Result<Copies, String>,
    notice: Notice<'_>,
) -> Result<(), String> {
    let copies = copies?;
    let platform = connection.claude_platform().await?;
    let copy = copies
        .get(&platform, || notice("loading-claude", None))
        .await?;
    let unchecked = copy.unchecked.map(|why| {
        format!(
            "{} from this host, not checked for a newer version: {why}",
            copy.version
        )
    });
    installing(notice, unchecked.as_deref());
    connection
        .install_claude_copy(copy.file, &copy.version)
        .await
}

/// Places the Brood Server in the Workspace `up` started and opens its tunnel, installs Claude
/// Code where `with_claude` asks for it, and runs the create commands, marks them done, and runs
/// the start commands (SEC-lifecycle-and-host-commands §6). `copies` is the host's copy of Claude
/// Code, or why the host can keep none. `notice` gets the keys `placing`, `loading-claude`, and
/// `installing-claude` with a detail as each begins, `progress` the phases of the lifecycle
/// commands. Claude Code never ends it: the Workspace runs either way (OPS-claude-kept-on-host).
pub async fn run<B: Backend>(
    backend: &B,
    up: &Up,
    server_dir: &Path,
    with_claude: Option<Result<Copies, String>>,
    notice: Notice<'_>,
    progress: &(dyn Fn(Phase) + Send + Sync),
) -> Result<Ready, String> {
    notice("placing", None);
    let tunnel = open_tunnel(backend, &up.container, server_dir)
        .await
        .map_err(|e| e.to_string())?;
    let mut connection = Connection::connect(tunnel)
        .await
        .map_err(|e| e.to_string())?;
    let claude = match with_claude {
        Some(copies) => Some(provide_claude(&mut connection, copies, notice).await),
        None => None,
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
