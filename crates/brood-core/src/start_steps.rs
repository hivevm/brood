//! The steps before a start, for every UI alike: from what a caller asked and the settings to the
//! call of `workspace::start` or `rebuild::rebuild` (ARC-start-removal-steps-shared §1, §6). The
//! steps after a start stay with `after_start` of brood-api (ARC-start-removal-steps-shared §7).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::git_config::Git;
use crate::host_access::Allowed;
use crate::logins::Logins;
use crate::phases::Progress;
use crate::settings::{self, Kept};
use crate::workspace::{self, Request, Up, Workspace};
use crate::{Backend, CoreError};

/// What a caller asked of a start or a rebuild, parsed. What it leaves out the settings fill in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// The folder to clone a Git URL into; an empty one means the volume.
    pub into: Option<OsString>,
    /// Install Claude Code where the Workspace lacks it; the setting `start.claude` where `None`.
    pub claude: Option<bool>,
    /// Install `gh` where the Workspace lacks it; the setting `start.gh` where `None`.
    pub gh: Option<bool>,
    /// The collector `brood serve --otlp` names; `None` for `brood up` and `brood rebuild`
    /// (OPS-one-collector-shown-per-signal §8).
    pub otlp: Option<String>,
    /// The logins a new Workspace gets (SEC-logins-host-or-none §2).
    pub logins: Option<Logins>,
    /// The shared logins, which mean the host's (SEC-logins-host-or-none §2).
    pub share_logins: bool,
    /// The git configuration a new Workspace gets (SEC-git-config-in-a-volume §2).
    pub git: Option<Git>,
    /// Run a Git URL's `initializeCommand` on the host (SEC-lifecycle-and-host-commands §4).
    pub allow_host_command: bool,
    /// Run it only where it is this one: the API's answer to a refusal, which names the command.
    pub host_command: Option<String>,
    /// Let a Git URL's Workspace reach the host's ports its Definition names
    /// (SEC-host-ports-allowed-per-start §4).
    pub allow_host_ports: bool,
    /// Let a Git URL's Definition expose an `appPort` on the host address it names
    /// (API-daemon-exposes-app-ports §15).
    pub allow_exposure: bool,
    /// The host's paths and variables a Git URL's Definition may reach, by name
    /// (SEC-host-access-asked-each-start §4).
    pub allowed: Allowed,
    /// Show the Workspace's windows on the host's display (SEC-host-display-for-workspace §1).
    pub display: bool,
}

/// What a start begins from: a source, or the Workspace a rebuild replaces the container of.
pub enum Of<'a> {
    /// A local folder or a Git URL.
    Source(&'a str),
    /// The Workspace `found`, rebuilt from its source; `no_cache` builds without the engine's
    /// cache (API-workspace-rebuilt-from-its-definition §8).
    Rebuild {
        found: &'a Workspace,
        no_cache: bool,
    },
}

/// A Workspace started, and whether its steps after the start install Claude Code and `gh`.
#[derive(Debug)]
pub struct Started {
    pub up: Up,
    pub with_claude: bool,
    pub with_gh: bool,
}

/// A source as a start takes it, for `named`: a local folder, a folder named by its text alone, or
/// a Git URL cloned into the host folder `into` or, without one, into the volume.
pub enum Source<'a> {
    Folder(&'a Path),
    /// A folder named by its last part as written, without a read of the host: the preview's
    /// relative folder, which a start of the API refuses.
    Text(&'a Path),
    Url {
        url: &'a str,
        into: Option<&'a Path>,
    },
}

/// The folder and the name of a start's Workspace, as the start records them
/// (ARC-workspace-paths-and-clone-targets §2, §5).
#[derive(Debug)]
pub struct Named {
    /// The host folder a Git URL is cloned into, its links resolved; `None` for the volume and for
    /// a local folder.
    pub into: Option<PathBuf>,
    /// The Workspace's name, or why the start refuses it.
    pub name: Result<String, CoreError>,
    /// The folder the Workspace records as its source: a local folder's, its links resolved, or
    /// the clone's in the host folder; `Ok(None)` for a clone in the volume, which records the URL,
    /// and for a URL that names no repository.
    pub folder: Result<Option<PathBuf>, CoreError>,
}

/// The folder and the name that a start of `source` records, read on the host as the start reads
/// them: the one function of both the start and its preview. A caller bounds the read; `Text`
/// reads nothing.
pub fn named(source: Source<'_>) -> Named {
    match source {
        Source::Folder(folder) => {
            let source = workspace::source_folder(folder);
            // The name of the folder a link leads to; of the folder as named where it is not there.
            let name = workspace::name_of_folder(source.as_deref().unwrap_or(folder));
            Named {
                into: None,
                name,
                folder: source.map(Some),
            }
        }
        Source::Text(folder) => Named {
            into: None,
            name: workspace::name_of_folder(folder),
            folder: Ok(None),
        },
        Source::Url { url, into } => {
            let into = into.map(crate::git::host_parent);
            let name = crate::git::repo_name(url);
            // No folder where the URL names no repository, which the start refuses by its name.
            let folder = Ok(into
                .as_ref()
                .zip(name.as_ref().ok())
                .map(|(i, n)| i.join(n)));
            Named { into, name, folder }
        }
    }
}

/// The one text that refuses the shared logins with a choice other than the host's.
pub const SHARED_LOGINS_CONTRADICTED: &str =
    "the shared logins mean the host's logins, and the choice of logins names others";

/// The start of `source` that `options` asked for, with the settings `kept` for the rest. The
/// shared logins are the host's logins, and refused beside another choice (§6.2).
pub(crate) fn settle(
    kept: &Kept,
    source: &str,
    options: Options,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<settings::Start, CoreError> {
    let Options {
        into,
        claude,
        gh,
        otlp,
        logins,
        share_logins,
        git,
        allow_host_command,
        host_command,
        allow_host_ports,
        allow_exposure,
        allowed,
        display,
    } = options;
    if share_logins && logins.as_ref().is_some_and(|l| *l != Logins::HOST) {
        return Err(CoreError::Workspace(SHARED_LOGINS_CONTRADICTED.into()));
    }
    let asked = settings::Asked {
        into,
        claude,
        gh,
        otlp,
        request: Request {
            allow_host_command,
            host_command,
            logins: logins.or(share_logins.then_some(Logins::HOST)),
            git,
            allow_host_ports,
            allow_exposure,
            allowed,
            display,
            ..Request::default()
        },
    };
    Ok(kept.start(source, asked, env))
}

/// Starts the Workspace that `of` names, as `options` and the settings `kept` ask: a start of a
/// source through `workspace::start`, or a rebuild through `rebuild::rebuild`. `connect` reaches
/// the engine, which a start of a source does only after the checks that need none.
#[allow(clippy::too_many_arguments)]
pub async fn start<'b, B: Backend + 'b>(
    connect: impl FnOnce() -> Result<&'b B, CoreError>,
    kept: &Kept,
    of: Of<'_>,
    options: Options,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    progress: Progress<'_>,
) -> Result<Started, CoreError> {
    let source = match &of {
        Of::Source(source) => *source,
        Of::Rebuild { found, .. } => found.source.as_str(),
    };
    let start = settle(kept, source, options, env)?;
    let (with_claude, with_gh) = (start.request.with_claude, start.request.with_gh);
    let into = start.into.clone();
    let settled = start.settled();
    let up = match of {
        Of::Source(source) => {
            workspace::start(
                connect,
                source,
                into.as_deref(),
                host_user,
                env,
                settled,
                progress,
            )
            .await?
        }
        Of::Rebuild { found, no_cache } => {
            let backend = connect()?;
            let name = &found.name;
            crate::rebuild::rebuild(backend, name, host_user, env, settled, no_cache, progress)
                .await?
        }
    };
    Ok(Started {
        up,
        with_claude,
        with_gh,
    })
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-start-removal-steps-shared
    use super::*;

    fn no_env(_: &str) -> Option<String> {
        None
    }

    fn settled(options: Options) -> Result<settings::Start, CoreError> {
        settle(&Kept::default(), "/src/alpha", options, &no_env)
    }

    #[test]
    fn the_shared_logins_with_host_start_and_with_another_choice_are_refused_by_one_text() {
        let shared = |logins: Option<&str>| Options {
            logins: logins.map(|l| Logins::parse(l).unwrap()),
            share_logins: true,
            ..Options::default()
        };
        for logins in [None, Some("host")] {
            let start = settled(shared(logins)).unwrap();
            assert_eq!(start.request.logins, Some(Logins::HOST), "{logins:?}");
        }
        for logins in ["none", "host:gh", "host:claude"] {
            let refused = settled(shared(Some(logins))).unwrap_err();
            assert_eq!(refused.to_string(), SHARED_LOGINS_CONTRADICTED, "{logins}");
        }
        // Without them, the choice stands as given.
        let none = Options {
            logins: Some(Logins::parse("none").unwrap()),
            ..Options::default()
        };
        assert_eq!(
            settled(none).unwrap().request.logins,
            Some(Logins::parse("none").unwrap())
        );
    }

    #[test]
    fn the_pin_the_allowances_and_the_display_reach_the_start_as_the_caller_gave_them() {
        let allowed = Allowed {
            paths: vec!["/host/a".into()],
            env: vec!["TOKEN".into()],
        };
        let options = Options {
            allow_host_command: true,
            host_command: Some("make init".into()),
            allow_host_ports: true,
            allow_exposure: true,
            allowed: allowed.clone(),
            display: true,
            git: Some(Git::parse("none").unwrap()),
            ..Options::default()
        };
        let request = settled(options).unwrap().request;
        assert!(request.allow_host_command);
        assert_eq!(request.host_command.as_deref(), Some("make init"));
        assert!(request.allow_host_ports);
        assert!(request.allow_exposure);
        assert_eq!(request.allowed, allowed);
        assert!(request.display);
        assert_eq!(request.git, Some(Git::parse("none").unwrap()));
        // What the caller leaves out stays off.
        let request = settled(Options::default()).unwrap().request;
        assert!(!request.allow_host_command && request.host_command.is_none());
        assert!(!request.allow_host_ports && !request.allow_exposure && !request.display);
    }

    #[test]
    fn the_choice_of_claude_codes_install_is_the_callers_and_else_the_settings() {
        for (claude, with) in [(None, true), (Some(true), true), (Some(false), false)] {
            let options = Options {
                claude,
                gh: claude,
                ..Options::default()
            };
            let request = settled(options).unwrap().request;
            assert_eq!((request.with_claude, request.with_gh), (with, with));
        }
    }

    #[test]
    fn the_collector_is_the_callers() {
        let options = Options {
            otlp: Some("http://127.0.0.1:4318".into()),
            ..Options::default()
        };
        let filled = settled(options).unwrap().filled;
        assert_eq!(filled.collector_port, Some(4318), "{filled:?}");
        assert!(!filled.telemetry.is_empty(), "{filled:?}");
        // `brood up` passes none, and no setting names one here.
        let filled = settled(Options::default()).unwrap().filled;
        assert!(filled.telemetry.is_empty() && filled.collector_port.is_none());
    }
}
