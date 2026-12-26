//! The labels Brood writes, on the containers of Workspaces and of helpers, on volumes, and on the
//! images it derives, and the choices a container keeps from its creation, as its labels record
//! them (ARC-record-labels-in-one-module). Every key of such a label stands here, and each reader
//! and writer of a Workspace's record: the list of Workspaces, a start of an existing container, a
//! rebuild, and `brood-api` read a container's choices through `Kept` alone, so that a label added
//! later is added here and its tests in one place. Each key and each value stays byte-identical
//! with the last release, since the engine cannot change the labels of an existing container (§11).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use brood_devcontainer::AppPort;

use crate::CoreError;
use crate::git_config::Git;
use crate::logins::Logins;

/// The prefix of every key of Brood's, by which a start finds the labels of Brood an image carries
/// (§7).
pub const PREFIX: &str = "brood.";
/// The label that marks a container as a Workspace and holds its name.
pub const NAME_LABEL: &str = "brood.workspace";
/// The label that holds a Workspace's source; a volume of a Workspace's own carries it too
/// (SEC-git-config-in-a-volume §5, OPS-claude-data-kept-per-workspace §3).
pub const SOURCE_LABEL: &str = "brood.source";
/// The label with the choice of logins a container was created with (SEC-logins-host-or-none §5).
pub const LOGINS_LABEL: &str = "brood.logins";
/// The label with the choice of git a container was created with (SEC-git-config-in-a-volume §12).
pub const GIT_LABEL: &str = "brood.git";
/// The label of a container given the host's display (SEC-host-display-for-workspace §5).
pub const DISPLAY_LABEL: &str = "brood.display";
/// The label with a container's folder of Claude Code's data (OPS-claude-data-kept-per-workspace
/// §2).
pub const CLAUDE_DATA_LABEL: &str = "brood.claudeData";
/// The label that tells a Workspace made from a Git URL, `true`, from one of a folder the user
/// named, `false`; a clone in a host folder has that folder as its source either way.
pub const FROM_URL_LABEL: &str = "brood.from-url";
/// The label that records the ports of `appPort`, as `<host>:<container>` pairs separated by
/// commas (API-daemon-exposes-app-ports §13).
pub const APP_PORTS_LABEL: &str = "brood.app-ports";
/// The label that records each `appPort` exposed on a host address, as `<address>:<host port>`
/// separated by commas, an IPv6 address in brackets (API-daemon-exposes-app-ports §15).
pub const EXPOSED_LABEL: &str = "brood.exposed";
/// The label that records the ports of the host's loopback the Workspace reaches, separated by
/// commas (SEC-host-ports-refuse-the-engine §4).
pub const HOST_PORTS_LABEL: &str = "brood.host-ports";
/// The label that records the port of the host's loopback where the collector of the telemetry
/// listens (OPS-one-collector-shown-per-signal §9).
pub const COLLECTOR_PORT_LABEL: &str = "brood.collector-port";
/// The label of a helper's container, with what it does, so that no list takes it for a Workspace.
pub const HELPER_LABEL: &str = "brood.helper";
/// The label of a derived image with the digest reference of each Feature in it
/// (ARC-features-fetched-and-committed §7).
pub const FEATURES_LABEL: &str = "brood.features";
/// The label of a derived image with what of the host's IDs it keeps (ARC-host-ids-gated-per-engine
/// §5).
pub const IDS_KEPT_LABEL: &str = "brood.ids-kept";

/// Whether Brood started the container with `labels`: a Workspace's or a helper's.
pub fn of_brood(labels: &HashMap<String, String>) -> bool {
    labels.contains_key(NAME_LABEL) || labels.contains_key(HELPER_LABEL)
}

/// The name of the Workspace whose container has `labels`.
pub fn name_of(labels: &HashMap<String, String>) -> Option<&String> {
    labels.get(NAME_LABEL)
}

/// The source of the Workspace whose container, or whose own volume, has `labels`.
pub fn source_of(labels: &HashMap<String, String>) -> Option<&String> {
    labels.get(SOURCE_LABEL)
}

/// The text of the label that says where the source of the container with `labels` came from,
/// where it has one.
pub(crate) fn from_url_of(labels: &HashMap<String, String>) -> Option<&str> {
    labels.get(FROM_URL_LABEL).map(String::as_str)
}

/// The labels a helper's container is created with, `role` saying what it does.
pub(crate) fn of_helper(role: &str) -> HashMap<String, String> {
    HashMap::from([(HELPER_LABEL.to_string(), role.to_string())])
}

/// The labels a volume of a Workspace's own is created with: its source.
pub(crate) fn of_own_volume(source: String) -> HashMap<String, String> {
    HashMap::from([(SOURCE_LABEL.to_string(), source)])
}

/// Records in `labels`, of a new container, that it is given the host's display
/// (SEC-host-display-for-workspace §5).
pub(crate) fn give_display(labels: &mut HashMap<String, String>) {
    labels.insert(DISPLAY_LABEL.to_string(), "1".into());
}

/// What a new Workspace's container records of itself, the writing half of its spec.
pub(crate) struct Written<'a> {
    pub name: &'a str,
    pub source: &'a str,
    pub logins: &'a Logins,
    pub git: &'a Git,
    pub from_url: bool,
    /// Its folder of Claude Code's data, where it has one.
    pub claude_data: Option<String>,
    /// The ports of the host it reaches.
    pub host_ports: &'a [u16],
    /// The ports of `appPort`.
    pub app_ports: &'a [AppPort],
    /// The host addresses its `appPort` exposes on.
    pub exposed: &'a [SocketAddr],
    /// The port of the host's loopback where the collector listens, where it is held.
    pub collector_port: Option<u16>,
}

impl Written<'_> {
    /// The labels, each key and value as the last release writes them (§11).
    pub(crate) fn labels(&self) -> HashMap<String, String> {
        let mut labels = HashMap::from([
            (NAME_LABEL.to_string(), self.name.to_string()),
            (SOURCE_LABEL.to_string(), self.source.to_string()),
            (LOGINS_LABEL.to_string(), self.logins.to_string()),
            (GIT_LABEL.to_string(), self.git.to_string()),
            (FROM_URL_LABEL.to_string(), self.from_url.to_string()),
        ]);
        if let Some(folder) = &self.claude_data {
            labels.insert(CLAUDE_DATA_LABEL.to_string(), folder.clone());
        }
        if !self.host_ports.is_empty() {
            let ports: Vec<String> = self.host_ports.iter().map(u16::to_string).collect();
            labels.insert(HOST_PORTS_LABEL.to_string(), ports.join(","));
        }
        if !self.app_ports.is_empty() {
            let pairs: Vec<String> = self
                .app_ports
                .iter()
                .map(|p| format!("{}:{}", p.host, p.container))
                .collect();
            labels.insert(APP_PORTS_LABEL.to_string(), pairs.join(","));
        }
        if !self.exposed.is_empty() {
            labels.insert(EXPOSED_LABEL.to_string(), exposed_text(self.exposed));
        }
        if let Some(port) = self.collector_port {
            labels.insert(COLLECTOR_PORT_LABEL.to_string(), port.to_string());
        }
        labels
    }
}

/// What a container was created with, by its labels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The logins, by `brood.logins`; `None` where a brood before the label made it
    /// (SEC-logins-host-or-none §5).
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
    /// The pairs of `host:container` of its `appPort`, by `brood.app-ports`
    /// (API-daemon-exposes-app-ports §13).
    pub app_ports: Vec<AppPort>,
    /// The port of the host's loopback where the collector listens, by `brood.collector-port`
    /// (OPS-one-collector-shown-per-signal §9).
    pub collector_port: Option<u16>,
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
            logins: logins_of(labels, workspace, chosen.logins)?,
            display: labels.get(DISPLAY_LABEL).is_some_and(|value| value == "1"),
            git: git_of(labels, workspace, chosen.git)?,
            claude_data: labels.get(CLAUDE_DATA_LABEL).map(PathBuf::from),
            exposed: exposed_of(labels),
            host_ports: host_ports_of(labels),
            app_ports: app_ports_of(labels),
            collector_port: collector_port_of(labels),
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
    /// the addresses, the ports, and the collector follow the Definition, the permissions of the
    /// call, and the telemetry of the start (API-workspace-rebuilt-from-its-definition §6), so
    /// none of them is asked for.
    pub fn again(&self) -> Again {
        let Self {
            logins,
            display,
            git,
            claude_data: _,
            exposed: _,
            host_ports: _,
            app_ports: _,
            collector_port: _,
        } = self;
        Again {
            logins: logins.clone(),
            git: git.clone(),
            display: *display,
        }
    }
}

/// Whether the display a container with `labels` has is the user's choice, so that a new
/// container is given it again (§10). Before the label of the source, an image could name the
/// display in Brood's place, and only a folder that shows its source a local one tells. `from_url`
/// is what the caller read of the source's origin; the list reads no folder and passes none, so
/// such a container's display is named to no start.
pub(crate) fn display_again(labels: &HashMap<String, String>, from_url: Option<bool>) -> bool {
    let labelled = labels.contains_key(FROM_URL_LABEL);
    let has = labels.get(DISPLAY_LABEL).is_some_and(|value| value == "1");
    has && (labelled || from_url == Some(false))
}

/// What the list of Workspaces shows of a container by its labels: its name and source, the texts
/// of its choices as its labels hold them, and what a new container is asked for to keep them.
pub(crate) struct Listed {
    pub name: String,
    pub source: String,
    pub kept: Kept,
    pub again: Again,
    pub logins: Option<String>,
    pub git: Option<String>,
    pub claude_data: Option<String>,
}

impl Listed {
    /// The record of the container with `labels`, none where it names no Workspace.
    pub(crate) fn of(labels: &HashMap<String, String>) -> Option<Self> {
        let kept = Kept::listed(labels);
        let mut again = kept.again();
        again.display = display_again(labels, None);
        Some(Self {
            name: name_of(labels).filter(|n| !n.is_empty())?.clone(),
            source: source_of(labels).cloned().unwrap_or_default(),
            kept,
            again,
            logins: labels.get(LOGINS_LABEL).cloned(),
            git: labels.get(GIT_LABEL).cloned(),
            claude_data: labels.get(CLAUDE_DATA_LABEL).cloned(),
        })
    }
}

/// The entries of `EXPOSED_LABEL` for `exposed`.
pub(crate) fn exposed_text(exposed: &[SocketAddr]) -> String {
    let entries: Vec<String> = exposed.iter().map(ToString::to_string).collect();
    entries.join(",")
}

/// The port of `COLLECTOR_PORT_LABEL`, where it holds one.
pub(crate) fn collector_port_of(labels: &HashMap<String, String>) -> Option<u16> {
    labels.get(COLLECTOR_PORT_LABEL)?.trim().parse().ok()
}

/// The ports of `HOST_PORTS_LABEL`; an entry it cannot read is passed by.
pub(crate) fn host_ports_of(labels: &HashMap<String, String>) -> Vec<u16> {
    listed_of(labels, HOST_PORTS_LABEL, |port| port.parse().ok())
}

/// The host addresses and ports of `EXPOSED_LABEL`; an entry it cannot read is passed by.
pub(crate) fn exposed_of(labels: &HashMap<String, String>) -> Vec<SocketAddr> {
    listed_of(labels, EXPOSED_LABEL, |entry| entry.parse().ok())
}

/// The pairs of `host:container` of `APP_PORTS_LABEL`; an entry it cannot read is passed by.
pub(crate) fn app_ports_of(labels: &HashMap<String, String>) -> Vec<AppPort> {
    listed_of(labels, APP_PORTS_LABEL, |pair| {
        let (host, container) = pair.split_once(':')?;
        Some(AppPort {
            host: host.trim().parse().ok()?,
            container: container.trim().parse().ok()?,
            address: None,
        })
    })
}

/// The entries of the label `key`, separated by commas; an entry `parse` cannot read is passed by.
fn listed_of<T>(
    labels: &HashMap<String, String>,
    key: &str,
    parse: impl Fn(&str) -> Option<T>,
) -> Vec<T> {
    labels
        .get(key)
        .map(|text| text.split(',').filter_map(|e| parse(e.trim())).collect())
        .unwrap_or_default()
}

/// The choice of logins that the label of a container names, none where a brood before the label
/// made it. A label that Brood cannot read, such as one that names a profile of an older Brood, is
/// refused by name, with `workspace` named as the container's: nothing else tells which logins the
/// container has. A rebuild whose call names a choice (`chosen`) makes the container anew with it
/// (SEC-logins-host-or-none §5).
fn logins_of(
    labels: &HashMap<String, String>,
    workspace: &str,
    chosen: bool,
) -> Result<Option<Logins>, CoreError> {
    let Some(text) = labels.get(LOGINS_LABEL) else {
        return Ok(None);
    };
    match Logins::parse(text) {
        Ok(logins) => Ok(Some(logins)),
        Err(_) if chosen => Ok(None),
        Err(error) => Err(CoreError::Workspace(format!(
            "the label {LOGINS_LABEL} '{text}' of the container of '{workspace}' cannot be read \
             ({error}), so brood cannot tell which logins it has; `brood rebuild {workspace} \
             --logins <choice>` makes it anew with a choice, and `brood rm {workspace}` removes \
             that container"
        ))),
    }
}

/// The choice of git that the label of a container names; `None` where Brood made it before the
/// label. A label that is no choice is refused by its text, with `brood rm <name>`, unless a
/// rebuild names a choice (`chosen`) and so makes the container anew
/// (SEC-git-config-in-a-volume §12).
fn git_of(
    labels: &HashMap<String, String>,
    workspace: &str,
    chosen: bool,
) -> Result<Option<Git>, CoreError> {
    let Some(text) = labels.get(GIT_LABEL) else {
        return Ok(None);
    };
    match Git::parse(text) {
        Ok(git) => Ok(Some(git)),
        Err(_) if chosen => Ok(None),
        Err(error) => Err(CoreError::Workspace(format!(
            "the label {GIT_LABEL} '{text}' of the container of '{workspace}' cannot be read \
             ({error}), so brood cannot tell which git configuration it has; `brood rebuild \
             {workspace} --git <choice>` makes it anew with a choice, and `brood rm {workspace}` \
             removes that container"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A label set as the last release (0.10.1) writes it on a new local folder's container, but
    /// for the source and the folder of Claude Code's data, which follow the test's folders.
    fn of_release(source: &str, claude_data: &str) -> HashMap<String, String> {
        [
            ("brood.workspace", "alpha"),
            ("brood.source", source),
            ("brood.logins", "host:claude"),
            ("brood.git", "host"),
            ("brood.from-url", "false"),
            ("brood.claudeData", claude_data),
            ("brood.host-ports", "9222,5432"),
            ("brood.app-ports", "4320:4320,8080:80,3000:3000"),
            ("brood.exposed", "0.0.0.0:4320,[::]:8080"),
            ("brood.collector-port", "4318"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into()
    }

    // Verifies: ARC-record-labels-in-one-module
    #[test]
    fn each_key_is_the_text_of_the_last_release() {
        let keys = [
            (PREFIX, "brood."),
            (NAME_LABEL, "brood.workspace"),
            (SOURCE_LABEL, "brood.source"),
            (LOGINS_LABEL, "brood.logins"),
            (GIT_LABEL, "brood.git"),
            (DISPLAY_LABEL, "brood.display"),
            (CLAUDE_DATA_LABEL, "brood.claudeData"),
            (FROM_URL_LABEL, "brood.from-url"),
            (APP_PORTS_LABEL, "brood.app-ports"),
            (EXPOSED_LABEL, "brood.exposed"),
            (HOST_PORTS_LABEL, "brood.host-ports"),
            (COLLECTOR_PORT_LABEL, "brood.collector-port"),
            (HELPER_LABEL, "brood.helper"),
            (FEATURES_LABEL, "brood.features"),
            (IDS_KEPT_LABEL, "brood.ids-kept"),
        ];
        for (key, release) in keys {
            assert_eq!(key, release);
        }
        let mut display = HashMap::new();
        give_display(&mut display);
        assert_eq!(
            display,
            HashMap::from([("brood.display".into(), "1".into())])
        );
        let helper = of_helper("probe");
        assert_eq!(
            helper,
            HashMap::from([("brood.helper".into(), "probe".into())])
        );
        let volume = of_own_volume("/src/alpha".into());
        assert_eq!(
            volume,
            HashMap::from([("brood.source".into(), "/src/alpha".into())])
        );
    }

    /// An old container's labels, read through `Kept`, give every choice it was made with; a new
    /// container of the same plan gets the same keys and values, byte for byte (§9, §11).
    // Verifies: ARC-record-labels-in-one-module ARC-workspaces-recorded-as-container-labels
    #[test]
    fn a_label_set_of_the_last_release_reads_through_kept_and_a_new_container_gets_it_again() {
        use crate::workspace::tests::{folder, no_env};
        let source = folder(
            "labels-of-release",
            "alpha",
            r#"{
                "image": "debian",
                "appPort": ["0.0.0.0:4320:4320", "[::]:8080:80", 3000],
                "customizations": { "brood": { "hostPorts": [9222, 5432] } }
            }"#,
        );
        let mut planned = crate::workspace::plan(&source, &no_env).unwrap();
        planned.filled.collector_port = Some(4318);
        let data = planned.logins.claude_data.as_ref().unwrap();
        let data = data.of("alpha").display().to_string();
        let release = of_release(&source.display().to_string(), &data);
        let kept = Kept::read(&release, "alpha", Chosen::default()).unwrap();
        let port = |host, container| AppPort {
            host,
            container,
            address: None,
        };
        assert_eq!(
            kept,
            Kept {
                logins: Some(Logins::parse("host:claude").unwrap()),
                display: false,
                git: Some(Git::Host),
                claude_data: Some(data.clone().into()),
                exposed: vec![
                    "0.0.0.0:4320".parse().unwrap(),
                    "[::]:8080".parse().unwrap()
                ],
                host_ports: vec![9222, 5432],
                app_ports: vec![port(4320, 4320), port(8080, 80), port(3000, 3000)],
                collector_port: Some(4318),
            }
        );
        let listed = Listed::of(&release).unwrap();
        assert_eq!((listed.name.as_str(), listed.kept), ("alpha", kept));
        let mut labels = crate::workspace::spec(&planned).labels;
        labels.remove("devcontainer.metadata");
        assert_eq!(labels, release);
    }

    // Verifies: ARC-record-labels-in-one-module ARC-workspaces-recorded-as-container-labels
    #[test]
    fn one_function_reads_every_choice_and_refuses_an_unread_one_only_where_none_is_named() {
        let labels: HashMap<String, String> = [
            ("brood.logins", "host:gh"),
            ("brood.display", "1"),
            ("brood.git", "work"),
            ("brood.claudeData", "/data/alpha"),
            ("brood.exposed", "0.0.0.0:4320"),
            ("brood.host-ports", "5432,9222"),
            ("brood.app-ports", "4320:4320, x:1"),
            ("brood.collector-port", " 4317 "),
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
                app_ports: vec![AppPort {
                    host: 4320,
                    container: 4320,
                    address: None,
                }],
                collector_port: Some(4317),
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

    /// An old local folder's container, made before the label of the source, names the display.
    /// The list reads no folder and so names it to no start; a rebuild, whose folder shows the
    /// source a local one, gives it. Both read it by the one rule (§10).
    // Verifies: ARC-record-labels-in-one-module API-workspace-rebuilt-from-its-definition
    #[test]
    fn the_display_of_an_old_local_folders_container_is_read_by_one_rule() {
        let old: HashMap<String, String> = [
            ("brood.workspace", "alpha"),
            ("brood.source", "/src/alpha"),
            ("brood.display", "1"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into();
        assert!(Kept::listed(&old).display);
        assert!(!display_again(&old, None));
        assert!(!Listed::of(&old).unwrap().again.display);
        assert!(display_again(&old, Some(false)));
        assert!(!display_again(&old, Some(true)));
        // A container that carries the label tells by itself, with an origin or without.
        let mut labelled = old.clone();
        labelled.insert("brood.from-url".into(), "false".into());
        for origin in [None, Some(false), Some(true)] {
            assert!(display_again(&labelled, origin), "{origin:?}");
        }
        assert!(Listed::of(&labelled).unwrap().again.display);
        // Without the display, none of them gives it.
        labelled.remove("brood.display");
        for origin in [None, Some(false), Some(true)] {
            assert!(!display_again(&labelled, origin), "{origin:?}");
        }
    }

    /// No file under `crates/*/src/` but this one names a key of Brood's label: each names it
    /// through a constant or a function here (§8). The names of the telemetry's attributes and the
    /// gRPC package start with the prefix too, and stand outside the search.
    // Verifies: ARC-record-labels-in-one-module
    #[test]
    fn no_other_module_names_a_labels_key() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let spared = [
            "brood-core/src/labels.rs",
            "brood-api/src/telemetry.rs",
            "brood-proto/src/lib.rs",
        ];
        let needle = format!("\"{PREFIX}");
        let mut files = Vec::new();
        let mut folders: Vec<PathBuf> = std::fs::read_dir(&crates)
            .unwrap()
            .map(|entry| entry.unwrap().path().join("src"))
            .filter(|src| src.is_dir())
            .collect();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    files.push(path);
                }
            }
        }
        assert!(files.len() > 20, "{files:?}");
        let mut hits = Vec::new();
        for file in files {
            let name = file.strip_prefix(&crates).unwrap().display().to_string();
            if spared.contains(&name.as_str()) {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            for (n, line) in text.lines().enumerate() {
                if line.contains(&needle) {
                    hits.push(format!("{name}:{}: {}", n + 1, line.trim()));
                }
            }
        }
        assert!(
            hits.is_empty(),
            "keys of labels outside labels.rs:\n{}",
            hits.join("\n")
        );
    }

    // Verifies: SEC-logins-host-or-none
    #[test]
    fn a_label_that_is_no_choice_is_refused_but_for_a_rebuild_with_a_choice() {
        let labels = |text: &str| HashMap::from([(LOGINS_LABEL.to_string(), text.to_string())]);
        // One that names a profile of an older brood, and one that is no choice at all.
        for text in ["work", "Work!"] {
            let error = logins_of(&labels(text), "alpha", false)
                .unwrap_err()
                .to_string();
            for said in [
                LOGINS_LABEL,
                &format!("'{text}'"),
                "'alpha'",
                "cannot be read",
                "`brood rm alpha`",
                "`brood rebuild alpha --logins <choice>`",
            ] {
                assert!(error.contains(said), "{said}: {error}");
            }
            assert_eq!(logins_of(&labels(text), "alpha", true).unwrap(), None);
        }
        assert_eq!(
            logins_of(&labels("host:gh"), "alpha", false).unwrap(),
            Some(Logins::parse("host:gh").unwrap())
        );
        assert_eq!(logins_of(&HashMap::new(), "alpha", false).unwrap(), None);
    }

    // Verifies: SEC-git-config-in-a-volume
    #[test]
    fn an_unreadable_label_is_refused_with_brood_rm_unless_a_rebuild_chooses() {
        let labels = HashMap::from([(GIT_LABEL.to_string(), "Work!".to_string())]);
        let error = git_of(&labels, "alpha", false).unwrap_err().to_string();
        for said in [GIT_LABEL, "'Work!'", "brood rm alpha", "--git <choice>"] {
            assert!(error.contains(said), "{said}: {error}");
        }
        assert_eq!(git_of(&labels, "alpha", true).unwrap(), None);
        assert_eq!(git_of(&HashMap::new(), "alpha", false).unwrap(), None);
        let host = HashMap::from([(GIT_LABEL.to_string(), "none".to_string())]);
        assert_eq!(git_of(&host, "alpha", false).unwrap(), Some(Git::None));
    }
}
