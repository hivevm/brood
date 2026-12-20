//! The steps after a start, for `brood up` and the API's start alike: the Brood Server placed
//! and its tunnel opened, `gh` and Claude Code installed where the Workspace lacks them, and the
//! lifecycle commands run (ARC-start-steps-in-one-place).

use std::path::Path;

use brood_client::Connection;
use brood_client::claude::{self, ClaudeState};
use brood_core::claude::Login;
use brood_core::host_copy::{Copies, Program};
use brood_core::workspace::{self, Phase, Up};
use brood_core::{Backend, gh, open_tunnel};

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
        Err(why) => return ClaudeState::Unavailable(why),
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
    let unchecked = copy.unchecked.as_ref();
    let unchecked = unchecked.map(|why| not_checked(&copy.version, why));
    installing(notice, unchecked.as_deref());
    connection
        .install_claude_copy(copy.file, &copy.version)
        .await
}

/// Places the host's copy of `gh` in the Workspace where its login shell finds none
/// (OPS-gh-kept-on-host §1 to §4). The error says why it has none.
async fn provide_gh<B: Backend>(
    backend: &B,
    container: &str,
    connection: &mut Connection,
    copies: Result<Copies, String>,
    progress: &(dyn Fn(Phase) + Send + Sync),
) -> Result<(), String> {
    if connection.has_program("gh").await? {
        return Ok(());
    }
    let copies = copies?;
    let info = backend.inspect(container).await;
    let architecture = info.map_err(|e| e.to_string())?.architecture;
    let platform = gh::platform(&architecture)?;
    let copy = copies.get(platform, || progress(Phase::LoadingGh)).await?;
    let unchecked = copy.unchecked.as_ref();
    let unchecked = unchecked.map(|why| not_checked(&copy.version, why));
    progress(Phase::InstallingGh(unchecked));
    gh::place(backend, container, copy).await?;
    if connection.has_program("gh").await? {
        Ok(())
    } else {
        Err(format!("the login shell does not find {}", gh::PATH))
    }
}

/// Says that the host's copy of `version` serves unchecked, and why.
fn not_checked(version: &str, why: &str) -> String {
    format!("{version} from this host, not checked for a newer version: {why}")
}

/// Places the Brood Server in the Workspace `up` started and opens its tunnel, installs `gh` where
/// the Workspace has its login, and Claude Code where `with_claude` asks for it. Then it runs the
/// create commands, marks them done, and runs the start commands
/// (SEC-lifecycle-and-host-commands §6). `env` names the host's folder of the copies. `notice` gets
/// the keys `placing`, `loading-claude`, and `installing-claude` with a detail as each begins,
/// `progress` the phases of the lifecycle commands and of `gh`. Neither program ends it: the
/// Workspace runs either way
/// (OPS-claude-kept-on-host §9, OPS-gh-kept-on-host §5).
pub async fn run<B: Backend>(
    backend: &B,
    up: &Up,
    server_dir: &Path,
    with_claude: bool,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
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
    if up.logins.as_ref().is_some_and(|l| l.gives(Login::Gh)) {
        let copies = Copies::of_host(Program::Gh, &env);
        let given = provide_gh(backend, &up.container, &mut connection, copies, progress).await;
        if let Err(why) = given {
            progress(Phase::GhMissing(format!(
                "the Workspace has the login of gh and no gh: {why}"
            )));
        }
    }
    let claude = if with_claude {
        let copies = Copies::of_host(Program::Claude, &env);
        Some(provide_claude(&mut connection, copies, notice).await)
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
