//! The choices a container keeps from its creation, as its labels record them
//! (ARC-workspaces-recorded-as-container-labels). A start of an existing container, a rebuild, and
//! the list of Workspaces read them here alone, so that a choice added later is added to `Kept`
//! and its tests in one place.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use crate::CoreError;
use crate::git_config::Git;
use crate::logins::Logins;

/// What a container was created with, by its labels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The logins, by `brood.logins`; `None` where a brood before the label made it
    /// (SEC-logins-given-from-host §5).
    pub logins: Option<Logins>,
    /// Whether it was given the host's display, by `brood.display`
    /// (SEC-host-display-for-workspace §5).
    pub display: bool,
    /// The choice of git, by `brood.git`; `None` where a brood before the label made it
    /// (SEC-git-config-in-a-volume §12).
    pub git: Option<Git>,
    /// Its folder of Claude Code's data, by `brood.claudeData`; `None` where a brood before that
    /// layout made it (OPS-claude-data-kept-per-workspace §2, §12).
    pub claude_data: Option<PathBuf>,
    /// The host addresses its `appPort` exposes on, by `brood.exposed`
    /// (API-daemon-exposes-app-ports §15).
    pub exposed: Vec<SocketAddr>,
    /// The ports of the host it reaches, by `brood.host-ports`
    /// (SEC-host-ports-refuse-the-engine §4).
    pub host_ports: Vec<u16>,
}

/// Which choices a call names anew, so that a label of such a choice that Brood cannot read counts
/// as none instead of refusing the call (API-workspace-rebuilt-from-its-definition §5).
#[derive(Clone, Copy, Debug, Default)]
pub struct Chosen {
    pub logins: bool,
    pub git: bool,
}

/// What a new container is asked for so that it keeps the choices of the old one, where the call
/// names no other (API-workspace-rebuilt-from-its-definition §5, SEC-git-config-in-a-volume §2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Again {
    pub logins: Option<Logins>,
    pub git: Option<Git>,
    pub display: bool,
}

impl Kept {
    /// The choices `labels`, of the container of the Workspace `workspace`, record. A label of the
    /// logins or of git that Brood cannot read is refused by name, unless `chosen` says the call
    /// names that choice anew.
    pub(crate) fn read(
        labels: &HashMap<String, String>,
        workspace: &str,
        chosen: Chosen,
    ) -> Result<Self, CoreError> {
        Ok(Self {
            logins: crate::logins::logins_of_label(labels, workspace, chosen.logins)?,
            display: crate::display::has_display(labels),
            git: crate::git_config::git_of_label(labels, workspace, chosen.git)?,
            claude_data: labels
                .get(crate::claude_data::DATA_LABEL)
                .map(PathBuf::from),
            exposed: crate::workspace::exposed_of(labels),
            host_ports: crate::workspace::host_ports_of(labels),
        })
    }

    /// The choices `labels` record, where a label that Brood cannot read counts as none: what the
    /// list of Workspaces reports, and a start that makes a new container then refuses no longer.
    pub fn listed(labels: &HashMap<String, String>) -> Self {
        let chosen = Chosen {
            logins: true,
            git: true,
        };
        // Only the logins and git can fail to be read, and `chosen` names both, so this never
        // fails; a field that can fail otherwise must not empty the list.
        let read = Self::read(labels, "", chosen);
        debug_assert!(read.is_ok(), "{read:?}");
        read.unwrap_or_default()
    }

    /// What a new container is asked for to keep these choices. The folder of Claude Code's data
    /// follows the Workspace's name and the setting (OPS-claude-data-kept-per-workspace §9), and
    /// the addresses and the host's ports follow the Definition and the permissions of the call
    /// (API-workspace-rebuilt-from-its-definition §6), so none of them is asked for.
    pub fn again(&self) -> Again {
        let Self {
            logins,
            display,
            git,
            claude_data: _,
            exposed: _,
            host_ports: _,
        } = self;
        Again {
            logins: logins.clone(),
            git: git.clone(),
            display: *display,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: ARC-workspaces-recorded-as-container-labels
    #[test]
    fn one_function_reads_every_choice_and_refuses_an_unread_one_only_where_none_is_named() {
        let labels: HashMap<String, String> = [
            ("brood.logins", "host:gh"),
            ("brood.display", "1"),
            ("brood.git", "work"),
            ("brood.claudeData", "/data/alpha"),
            ("brood.exposed", "0.0.0.0:4320"),
            ("brood.host-ports", "5432,9222"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into();
        let kept = Kept::read(&labels, "alpha", Chosen::default()).unwrap();
        assert_eq!(
            kept,
            Kept {
                logins: Some(Logins::parse("host:gh").unwrap()),
                display: true,
                git: Some(Git::Profile("work".into())),
                claude_data: Some("/data/alpha".into()),
                exposed: vec!["0.0.0.0:4320".parse().unwrap()],
                host_ports: vec![5432, 9222],
            }
        );
        assert_eq!(Kept::listed(&labels), kept);
        assert_eq!(Kept::listed(&HashMap::new()), Kept::default());
        let mut unread = labels.clone();
        unread.insert("brood.git".into(), "Work!".into());
        assert!(Kept::read(&unread, "alpha", Chosen::default()).is_err());
        let chosen = Chosen {
            git: true,
            ..Chosen::default()
        };
        let read = Kept::read(&unread, "alpha", chosen).unwrap();
        assert_eq!(read.git, None);
        assert_eq!(Kept::listed(&unread).logins, kept.logins);
    }
}
