//! A volume of a Workspace's own, by its kind: the volume of git's configuration
//! (SEC-git-config-in-a-volume §5) and that of Claude Code's data where the login is withheld
//! (OPS-claude-data-kept-per-workspace §8). Each is named after the Workspace, carries the label
//! `brood.source`, and is Brood's only with that label: one without it is none of Brood's, so it
//! is refused, and stays.

use std::collections::HashMap;

use crate::workspace::SOURCE_LABEL;
use crate::{Backend, CoreError, VolumeEntry};

/// The kind of a volume of a Workspace's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The volume of git's configuration (SEC-git-config-in-a-volume §5).
    Git,
    /// The volume of Claude Code's data without its login (OPS-claude-data-kept-per-workspace §8).
    ClaudeData,
}

/// The labels Brood creates a volume of either kind with: its source, as the record of Claude
/// Code's data names it (OPS-claude-data-kept-per-workspace §3, SEC-git-config-in-a-volume §5).
pub fn labels(source: &str) -> HashMap<String, String> {
    let source = crate::claude_data::recorded(source);
    HashMap::from([(SOURCE_LABEL.to_string(), source)])
}

/// The source the label of `volume` names, where it has one.
pub fn source_of(volume: &VolumeEntry) -> Option<&str> {
    volume.labels.get(SOURCE_LABEL).map(String::as_str)
}

impl Kind {
    /// The prefix of the name of a volume of this kind, before the Workspace's name.
    fn prefix(self) -> &'static str {
        match self {
            Self::Git => "brood-git-",
            Self::ClaudeData => "brood-claude-",
        }
    }

    /// The volume of this kind of the Workspace `name`.
    pub fn volume(self, name: &str) -> String {
        format!("{}{name}", self.prefix())
    }

    /// The Workspace whose volume of this kind `volume` names, where it names one.
    pub fn workspace_of(self, volume: &str) -> Option<&str> {
        volume.strip_prefix(self.prefix())
    }

    /// Whether `volumes` hold Brood's volume of this kind of the Workspace `name`: one of its name
    /// with the label of its source.
    pub fn has_own(self, volumes: &[VolumeEntry], name: &str) -> bool {
        let volume = self.volume(name);
        volumes
            .iter()
            .any(|v| v.name == volume && source_of(v).is_some())
    }

    /// Refuses, before the engine pulls, builds, or creates anything, a volume of this kind of the
    /// Workspace `name` among `volumes` without the label, in this kind's words for the source
    /// `source`. Gives the source the label of one that is there names, and `None` where there is
    /// none.
    pub fn take_up<'a>(
        self,
        volumes: &'a [VolumeEntry],
        name: &str,
        source: &str,
    ) -> Result<Option<&'a str>, CoreError> {
        let volume = self.volume(name);
        let Some(found) = volumes.iter().find(|v| v.name == volume) else {
            return Ok(None);
        };
        match (source_of(found), self) {
            (Some(labelled), _) => Ok(Some(labelled)),
            (None, Self::Git) => Err(crate::git_config::unlabelled(name)),
            (None, Self::ClaudeData) => Err(crate::claude_data::refused_volume(
                name,
                source,
                "no label of its source",
            )),
        }
    }

    /// Creates the volume of this kind of the Workspace `name` with the labels of its source
    /// `source`, before any container mounts it, so that the engine makes none without them.
    pub async fn create<B: Backend>(
        self,
        backend: &B,
        name: &str,
        source: &str,
    ) -> Result<(), CoreError> {
        backend
            .create_volume(&self.volume(name), &labels(source))
            .await
    }

    /// Removes Brood's volume of this kind of the Workspace `name`, which `has_own` tells; one
    /// without the label stays. Gives whether one went.
    pub async fn remove<B: Backend>(self, backend: &B, name: &str) -> Result<bool, CoreError> {
        if !self.has_own(&backend.volumes().await?, name) {
            return Ok(false);
        }
        backend.remove_volume(&self.volume(name)).await?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-git-config-in-a-volume OPS-claude-data-kept-per-workspace
    use super::*;
    use crate::fake::FakeBackend;

    const KINDS: [Kind; 2] = [Kind::Git, Kind::ClaudeData];

    fn entry(name: &str, labels: HashMap<String, String>) -> VolumeEntry {
        VolumeEntry {
            name: name.into(),
            labels,
            ..VolumeEntry::default()
        }
    }

    #[test]
    fn each_kind_is_named_after_its_workspace() {
        assert_eq!(Kind::Git.volume("alpha"), "brood-git-alpha");
        assert_eq!(Kind::ClaudeData.volume("alpha"), "brood-claude-alpha");
    }

    #[test]
    fn the_workspace_of_a_volume_is_read_back_from_its_name_by_its_kind() {
        for kind in KINDS {
            assert_eq!(
                kind.workspace_of(&kind.volume("alpha")),
                Some("alpha"),
                "{kind:?}"
            );
            let other = KINDS.into_iter().find(|k| *k != kind).unwrap();
            assert_eq!(kind.workspace_of(&other.volume("alpha")), None, "{kind:?}");
            assert_eq!(kind.workspace_of("dc-projects"), None, "{kind:?}");
        }
    }

    #[test]
    fn a_volume_without_the_label_is_refused_by_name_for_either_kind() {
        for kind in KINDS {
            let volume = kind.volume("alpha");
            let foreign = [entry(&volume, HashMap::new())];
            assert!(!kind.has_own(&foreign, "alpha"), "{kind:?}");
            let error = kind
                .take_up(&foreign, "alpha", "/src/alpha")
                .unwrap_err()
                .to_string();
            assert!(error.contains(&volume), "{kind:?}: {error}");
            // Another kind's volume of the same Workspace is not this one.
            let other = KINDS.into_iter().find(|k| *k != kind).unwrap();
            assert_eq!(
                other.take_up(&foreign, "alpha", "/src/alpha").unwrap(),
                None
            );
        }
    }

    #[test]
    fn a_labelled_volume_of_either_kind_is_taken_up_with_the_source_it_names() {
        for kind in KINDS {
            let own = [entry(&kind.volume("alpha"), labels("/src/other"))];
            assert!(kind.has_own(&own, "alpha"), "{kind:?}");
            let taken = kind.take_up(&own, "alpha", "/src/alpha").unwrap();
            assert_eq!(taken, Some("/src/other"), "{kind:?}");
            assert_eq!(kind.take_up(&[], "alpha", "/src/alpha").unwrap(), None);
        }
    }

    #[tokio::test]
    async fn either_kind_is_created_with_its_label_and_only_brood_s_own_is_removed() {
        for kind in KINDS {
            let backend = FakeBackend::default();
            kind.create(&backend, "alpha", "/src/alpha").await.unwrap();
            let made = backend.made_volumes.lock().unwrap().clone();
            assert_eq!(made, [(kind.volume("alpha"), labels("/src/alpha"))]);

            // The volume made with its label is Brood's, and goes.
            assert!(kind.remove(&backend, "alpha").await.unwrap(), "{kind:?}");
            // One without the label stays.
            let foreign = (kind.volume("beta"), HashMap::new());
            backend.made_volumes.lock().unwrap().push(foreign);
            assert!(!kind.remove(&backend, "beta").await.unwrap(), "{kind:?}");
            let calls = backend.calls.lock().unwrap().clone();
            let removed: Vec<_> = calls
                .iter()
                .filter(|c| c.starts_with("remove volume"))
                .collect();
            assert_eq!(
                removed,
                [&format!("remove volume {}", kind.volume("alpha"))]
            );
        }
    }

    // Every volume of a Workspace's own is made here, so that a create elsewhere cannot leave out
    // its label, as a rebuild's trial once did for Claude Code's (9f7f9a6b).
    // The others name a shared volume by their constant `VOLUME`: `dc-projects` of the clones
    // (ARC-git-urls-cloned-by-helper §1) and `brood-features`.
    #[test]
    fn no_other_module_makes_a_volume_of_a_workspace_s_own() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        // The Backends' own `create_volume`, and this module.
        let skipped = ["own_volume.rs", "docker.rs", "fake.rs", "lib.rs"];
        let mut stack = vec![src];
        let mut elsewhere = Vec::new();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let file = path.file_name().unwrap().to_string_lossy().into_owned();
                if !file.ends_with(".rs") || skipped.contains(&file.as_str()) {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                for (at, line) in text.lines().enumerate() {
                    if line.contains("create_volume(") && !line.contains("create_volume(VOLUME") {
                        elsewhere.push(format!("{}:{}: {}", path.display(), at + 1, line.trim()));
                    }
                }
            }
        }
        assert!(elsewhere.is_empty(), "{elsewhere:#?}");
    }
}
