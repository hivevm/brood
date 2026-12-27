//! The steps after a start, for `brood up` and the API's start alike: the Brood Server placed
//! and its tunnel opened, `gh` and Claude Code installed where the Workspace lacks them, an older
//! Claude Code brought up to the host's copy, and the lifecycle commands run
//! (ARC-start-removal-steps-shared §7, OPS-programs-current-from-host-copies §2).

use brood_client::Connection;
use brood_client::claude::{self, ClaudeState};
use brood_core::host_copy::{Copies, Copy, Program};
use brood_core::phases::Phase;
use brood_core::workspace::{self, Up};
use brood_core::{Backend, Servers, gh, open_tunnel};

use crate::lifecycle;

/// A Workspace ready for its user: its open connection, and what became of Claude Code, `None`
/// where the caller skipped it.
pub struct Ready {
    pub connection: Connection,
    pub claude: Option<ClaudeState>,
}

/// The programs a start asks Brood to install where the Workspace lacks them.
#[derive(Clone, Copy)]
pub struct Wanted {
    pub claude: bool,
    pub gh: bool,
}

impl Wanted {
    /// What the steps before the start `started` chose to install.
    pub fn of(started: &brood_core::start_steps::Started) -> Self {
        Self {
            claude: started.with_claude,
            gh: started.with_gh,
        }
    }
}

/// Hears the key of each step as it begins, with a detail where there is one.
pub type Notice<'a> = &'a (dyn Fn(&'static str, Option<&str>) + Send + Sync);

/// How the Workspace holds Claude Code: `Present`, or what an install made of it, from the host's
/// copy, else with Anthropic's installer (OPS-programs-current-from-host-copies §2, §7, §9). One
/// the Workspace has is brought up to the copy where it is older.
async fn provide_claude(
    connection: &mut Connection,
    copies: Result<Copies, String>,
    notice: Notice<'_>,
) -> ClaudeState {
    match connection.has_claude().await {
        Ok(true) => return bring_up(connection, copies, notice).await,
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

/// What a start does with the Claude Code a Workspace has, beside the host's copy (§2).
#[derive(Debug, PartialEq, Eq)]
enum Had {
    /// It is of the copy's version or newer, and stays without a word.
    Stays,
    /// It is older, and the copy goes over it.
    Older,
    /// The versions cannot be compared, for the reason given.
    Unknown(String),
}

/// What a start does with a Claude Code of version `had` beside the copy of version `copy`.
fn judged(had: &str, copy: &str) -> Had {
    match claude::is_older(had, copy) {
        Some(true) => Had::Older,
        Some(false) => Had::Stays,
        None => Had::Unknown(format!(
            "the host's copy names the version '{copy}', which compares with none"
        )),
    }
}

/// What the start says once the copy of version `copy` went over Claude Code `had`, by the
/// version `claude --version` reads after it (§2).
#[derive(Debug, PartialEq)]
enum Then {
    /// The copy answers: the phase `claude-brought-up` names both versions.
    BroughtUp(String),
    /// Another answers, or none: the phase `claude-kept` says why.
    Kept(String),
}

fn after_install(had: &str, copy: &str, read: Result<String, String>) -> Then {
    match read {
        Ok(now) if now == copy => Then::BroughtUp(format!("Claude Code {had} → {copy}")),
        Ok(now) => Then::Kept(format!(
            "the host's copy {copy} is in ~/.local/bin, but another Claude Code stands first on \
             PATH and answers {now}"
        )),
        Err(why) => Then::Kept(format!(
            "the host's copy {copy} went over Claude Code {had}, but no version can be read \
             after: {why}"
        )),
    }
}

/// Why Claude Code `had` stays where no copy of the host's compares with it (§2).
fn uncompared(had: &str, why: &str) -> String {
    format!("Claude Code {had} stays, since no copy of the host's compares with it: {why}")
}

/// Brings the Claude Code a Workspace has up to the host's copy where it is older, and names
/// both versions once the copy answers. One of the copy's version or newer stays without a word.
/// One whose version cannot be read or compared, that the copy cannot replace, or that another
/// stands before on PATH, stays, and the phase `claude-kept` says why (§2, §9, §11).
async fn bring_up(
    connection: &mut Connection,
    copies: Result<Copies, String>,
    notice: Notice<'_>,
) -> ClaudeState {
    let kept = |why: String| {
        notice("claude-kept", Some(&why));
        ClaudeState::Present
    };
    let had = match connection.claude_version().await {
        Ok(had) => had,
        Err(why) => return kept(format!("the Workspace's Claude Code stays: {why}")),
    };
    let copy = match copy_for(connection, copies, notice).await {
        Ok(copy) => copy,
        Err(why) => return kept(uncompared(&had, &why)),
    };
    match judged(&had, &copy.version) {
        Had::Stays => ClaudeState::Present,
        Had::Unknown(why) => kept(uncompared(&had, &why)),
        Had::Older => {
            let unchecked = copy.unchecked.as_ref();
            let unchecked = unchecked.map(|why| not_checked(&copy.version, why));
            installing(notice, unchecked.as_deref());
            let installed = connection
                .install_claude_copy(copy.file, &copy.version)
                .await;
            if let Err(why) = installed {
                return kept(format!("Claude Code {had} stays: {why}"));
            }
            match after_install(&had, &copy.version, connection.claude_version().await) {
                Then::BroughtUp(both) => {
                    notice("claude-brought-up", Some(&both));
                    ClaudeState::Installed
                }
                Then::Kept(why) => kept(why),
            }
        }
    }
}

/// Tells that an install begins, the host's copy's or the installer's.
fn installing(notice: Notice<'_>, detail: Option<&str>) {
    notice("installing-claude", detail);
}

/// The host's copy for the Workspace's platform, loaded first where it is not current.
async fn copy_for(
    connection: &mut Connection,
    copies: Result<Copies, String>,
    notice: Notice<'_>,
) -> Result<Copy, String> {
    let copies = copies?;
    let platform = connection.claude_platform().await?;
    copies
        .get(&platform, || notice("loading-claude", None))
        .await
}

/// Installs the host's copy, loaded first where it is not current. The error says why it could not.
async fn install_copy(
    connection: &mut Connection,
    copies: Result<Copies, String>,
    notice: Notice<'_>,
) -> Result<(), String> {
    let copy = copy_for(connection, copies, notice).await?;
    let unchecked = copy.unchecked.as_ref();
    let unchecked = unchecked.map(|why| not_checked(&copy.version, why));
    installing(notice, unchecked.as_deref());
    connection
        .install_claude_copy(copy.file, &copy.version)
        .await
}

/// Places the host's copy of `gh` in the Workspace where its login shell finds none
/// (OPS-programs-current-from-host-copies §2 to §8). The error says why it has none.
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

/// Places the Brood Server in the Workspace `up` started and opens its tunnel, and installs those
/// of `gh` and Claude Code that are `wanted`, whichever logins the Workspace has. Then it runs the
/// create commands, marks them done, and runs the start commands
/// (SEC-lifecycle-and-host-commands §6). `env` names the host's folder of the copies. `notice` gets
/// the keys `placing`, `loading-claude`, `installing-claude`, `claude-brought-up`, and
/// `claude-kept` with a detail as each begins, `progress` the phases of the lifecycle commands and
/// of `gh`. Neither program ends it: the Workspace runs either way
/// (OPS-programs-current-from-host-copies §10).
pub async fn run<B: Backend>(
    backend: &B,
    up: &Up,
    servers: &Servers,
    wanted: Wanted,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    notice: Notice<'_>,
    progress: &(dyn Fn(Phase) + Send + Sync),
) -> Result<Ready, String> {
    notice("placing", None);
    let tunnel = open_tunnel(backend, &up.container, servers)
        .await
        .map_err(|e| e.to_string())?;
    let mut connection = Connection::connect(tunnel)
        .await
        .map_err(|e| e.to_string())?;
    if wanted.gh {
        let copies = Copies::of_host(Program::Gh, &env);
        let given = provide_gh(backend, &up.container, &mut connection, copies, progress).await;
        if let Err(why) = given {
            progress(Phase::GhMissing(format!("the Workspace has no gh: {why}")));
        }
    }
    let claude = if wanted.claude {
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

#[cfg(test)]
mod tests {
    //! Verifies: OPS-programs-current-from-host-copies
    use super::*;

    #[test]
    fn an_older_claude_code_is_brought_up_and_another_stays() {
        assert_eq!(judged("2.1.0", "2.1.352"), Had::Older);
        assert_eq!(judged("2.1.352", "2.1.352"), Had::Stays);
        assert_eq!(judged("3.0.0", "2.1.352"), Had::Stays);
        // A copy whose version is none to compare by brings nothing up.
        assert!(matches!(judged("2.1.0", "stable"), Had::Unknown(_)));
    }

    #[test]
    fn the_start_names_both_versions_only_where_the_copy_answers_after_the_install() {
        assert_eq!(
            after_install("2.1.0", "2.1.352", Ok("2.1.352".into())),
            Then::BroughtUp("Claude Code 2.1.0 → 2.1.352".into())
        );
        // Another Claude Code stands first on PATH, and still answers.
        let Then::Kept(why) = after_install("2.1.0", "2.1.352", Ok("2.1.0".into())) else {
            panic!("a Claude Code first on PATH is named brought up");
        };
        assert!(
            why.contains("first on PATH") && why.contains("2.1.0") && why.contains("2.1.352"),
            "{why}"
        );
        let Then::Kept(why) = after_install("2.1.0", "2.1.352", Err("it hung".into())) else {
            panic!("an unread version is named brought up");
        };
        assert!(why.contains("it hung"), "{why}");
    }

    #[test]
    fn a_claude_code_without_a_copy_to_compare_stays_and_the_start_says_why() {
        let why = uncompared("2.1.0", "the host has no curl");
        assert!(
            why.contains("2.1.0") && why.contains("the host has no curl"),
            "{why}"
        );
    }
}
