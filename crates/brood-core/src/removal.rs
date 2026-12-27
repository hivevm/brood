//! The removal of a Workspace with its container, git's volume, and its folder of Claude Code's
//! data with that folder's volume; and the removal of a kept folder whose Workspace is gone. Every
//! UI calls these, and none chains the parts itself (ARC-start-removal-steps-shared §1, §5).

use std::fmt;
use std::path::{Path, PathBuf};

use crate::git_config::VolumeGone;
use crate::own_volume::Kind;
use crate::workspace::Workspace;
use crate::{Backend, CoreError, claude_data, git_config, workspace};

/// What a removal of a Workspace removed.
#[derive(Debug)]
pub struct Removed {
    /// The Workspace whose container went.
    pub workspace: Workspace,
    /// What became of its volume of git's configuration (SEC-git-config-in-a-volume §14).
    pub git_volume: VolumeGone,
    /// What became of its folder of Claude Code's data; `None` where its container named none.
    pub claude_data: Option<DataGone>,
}

/// What became of the folder of Claude Code's data of a removed Workspace
/// (OPS-claude-data-kept-per-workspace §10).
#[derive(Debug, PartialEq, Eq)]
pub enum DataGone {
    /// It stays, as asked: the folder its label names.
    Kept(String),
    /// It went, as asked. `folder` is the folder that went, `None` where the label named no folder
    /// of Brood's, which stays. `volume` is its volume of §8 that went, where one did.
    Removed {
        folder: Option<PathBuf>,
        volume: Option<String>,
    },
}

/// Why a removal of a Workspace failed.
#[derive(Debug)]
pub enum Failed {
    /// Nothing went: the file of the current Workspace has no place, as without `HOME`.
    Unplaced(CoreError),
    /// Nothing went, or no more than the container, by the engine's or the host's error.
    Container(CoreError),
    /// The Workspace went, its data of Claude Code not.
    Data(Box<DataLeft>),
}

/// A removal whose container went, and whose data of Claude Code did not.
#[derive(Debug)]
pub struct DataLeft {
    /// The Workspace whose container went.
    pub workspace: Workspace,
    /// What became of its volume of git's configuration, which goes before the data.
    pub git_volume: VolumeGone,
    /// Why its data stays.
    pub error: CoreError,
}

impl fmt::Display for DataLeft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the container of '{}' is removed, its data of Claude Code not: {}",
            self.workspace.name, self.error
        )
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unplaced(e) | Self::Container(e) => write!(f, "{e}"),
            Self::Data(left) => write!(f, "{left}"),
        }
    }
}

impl std::error::Error for Failed {}

/// Removes the Workspace `name`: its container with all it runs, then its volume of git's
/// configuration without a question, then, where `remove_data` asks for it, its folder of Claude
/// Code's data and that folder's volume. Its clone or host folder stays (G-16). `env` gives the
/// host's variables, which name the file of the current Workspace; a Workspace that was current is
/// no longer.
///
/// A fault of git's volume stops nothing and is reported (SEC-git-config-in-a-volume §14). A
/// failed removal of the data is an error that carries what went.
pub async fn workspace<B: Backend>(
    backend: &B,
    name: &str,
    remove_data: bool,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<Removed, Failed> {
    let file = workspace::current_file_in(
        env("XDG_STATE_HOME").map(Into::into),
        env("HOME").map(Into::into),
    )
    .map_err(Failed::Unplaced)?;
    // The cookie lies in the state folder of these variables (SEC-host-display-for-workspace §3).
    let state = crate::display::state_dir(env);
    let removed = workspace::remove(backend, name, &file, state.as_deref())
        .await
        .map_err(Failed::Container)?;
    let git_volume = git_config::remove_after_workspace(backend, name).await;
    // The folder goes only once the container is gone, and only where it was asked for.
    let label = removed.claude_data.clone().filter(|l| !l.is_empty());
    let claude_data = match (label, remove_data) {
        (None, _) => None,
        (Some(label), false) => Some(DataGone::Kept(label)),
        (Some(label), true) => match data_of(backend, &label, name).await {
            Ok(gone) => Some(gone),
            Err(error) => {
                return Err(Failed::Data(Box::new(DataLeft {
                    workspace: removed,
                    git_volume,
                    error,
                })));
            }
        },
    };
    Ok(Removed {
        workspace: removed,
        git_volume,
        claude_data,
    })
}

/// Removes the folder of Claude Code's data that the label `label` of the gone Workspace `name`
/// names, then its volume, where it bears Brood's label, whether or not the folder still has its
/// record (OPS-claude-data-kept-per-workspace §8, §10, §11).
async fn data_of<B: Backend>(backend: &B, label: &str, name: &str) -> Result<DataGone, CoreError> {
    let (of, asked) = (label.to_string(), name.to_string());
    let folder = tokio::task::spawn_blocking(move || claude_data::remove_of(&of, &asked))
        .await
        .unwrap_or_else(|e| Err(CoreError::Workspace(e.to_string())))?;
    let volume = Kind::ClaudeData
        .remove(backend, name)
        .await?
        .then(|| Kind::ClaudeData.volume(name));
    Ok(DataGone::Removed { folder, volume })
}

/// What a removal of a kept folder of Claude Code's data removed: the folder, where there was one,
/// and its volume, where there was one (OPS-claude-data-kept-per-workspace §11).
#[derive(Debug, PartialEq, Eq)]
pub struct KeptGone {
    pub folder: Option<PathBuf>,
    pub volume: Option<String>,
}

/// Why a removal of a kept folder of Claude Code's data failed.
#[derive(Debug)]
pub enum KeptFailed {
    /// The engine did not list or remove.
    Engine(CoreError),
    /// The host's folder could not be removed.
    Host(CoreError),
    /// A Workspace of that name, or one that has the folder, exists.
    Held(CoreError),
    /// The name names no folder and no volume of Brood's.
    Unknown(CoreError),
}

impl fmt::Display for KeptFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(e) | Self::Host(e) | Self::Held(e) | Self::Unknown(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for KeptFailed {}

/// Removes the folder `name` of the data folder `data`, with its record and its volume, where its
/// Workspace is gone; a volume whose folder is gone goes alone. One whose Workspace exists is
/// refused (OPS-claude-data-kept-per-workspace §11).
pub async fn kept<B: Backend>(
    backend: &B,
    data: &Path,
    name: &str,
) -> Result<KeptGone, KeptFailed> {
    let workspaces = workspace::list(backend).await.map_err(KeptFailed::Engine)?;
    let volumes = backend.volumes().await.map_err(KeptFailed::Engine)?;
    let has_volume = Kind::ClaudeData.has_own(&volumes, name);
    // Both judge the same list of Workspaces, so a refusal for a held folder is told apart.
    let held = claude_data::held_by(data, name, &workspaces).is_some();
    let (of, asked) = (data.to_path_buf(), name.to_string());
    let removed = tokio::task::spawn_blocking(move || {
        claude_data::remove_kept(&of, &asked, &workspaces, has_volume)
    })
    .await
    .unwrap_or_else(|e| Err(CoreError::Io(std::io::Error::other(e.to_string()))));
    let folder = match removed {
        Ok(folder) => folder,
        Err(e @ CoreError::Io(_)) => return Err(KeptFailed::Host(e)),
        Err(e) if held => return Err(KeptFailed::Held(e)),
        Err(e) => return Err(KeptFailed::Unknown(e)),
    };
    let volume = Kind::ClaudeData.volume(name);
    if has_volume {
        backend
            .remove_volume(&volume)
            .await
            .map_err(KeptFailed::Engine)?;
    }
    Ok(KeptGone {
        folder,
        volume: has_volume.then_some(volume),
    })
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-start-removal-steps-shared OPS-claude-data-kept-per-workspace
    //! Verifies: SEC-git-config-in-a-volume
    use std::collections::HashMap;
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::ContainerSummary;
    use crate::fake::FakeBackend;
    use crate::labels;

    /// A folder of the test's own under the temp folder, empty.
    fn scratch(case: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("brood-rm-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// A fake with the exited Workspace `alpha` of container `1`, whose label names the folder of
    /// Claude Code's data `data/alpha`, with its record, and Brood's volumes of git and of that
    /// data.
    fn alpha(data: &Path) -> FakeBackend {
        std::fs::create_dir_all(data.join("alpha/projects")).unwrap();
        std::fs::write(data.join("alpha/projects/t.jsonl"), "0").unwrap();
        std::fs::write(data.join("alpha.brood-source"), "/src/alpha\n").unwrap();
        let labels = HashMap::from([
            (labels::NAME_LABEL.to_string(), "alpha".to_string()),
            (labels::SOURCE_LABEL.to_string(), "/src/alpha".to_string()),
            (
                labels::CLAUDE_DATA_LABEL.to_string(),
                data.join("alpha").display().to_string(),
            ),
        ]);
        let backend = FakeBackend {
            containers: vec![ContainerSummary {
                id: "1".into(),
                labels,
                state: "exited".into(),
            }]
            .into(),
            ..Default::default()
        };
        for volume in ["brood-git-alpha", "brood-claude-alpha"] {
            let made = (volume.to_string(), crate::own_volume::labels("/src/alpha"));
            backend.made_volumes.lock().unwrap().push(made);
        }
        backend
    }

    /// The host's variables of a test: a state folder of its own, and no `HOME`.
    fn env_of(state: &Path) -> impl Fn(&str) -> Option<String> + Sync + use<> {
        let state = state.display().to_string();
        move |name: &str| (name == "XDG_STATE_HOME").then(|| state.clone())
    }

    #[tokio::test]
    async fn a_removal_removes_the_container_then_gits_volume_then_the_data_asked_for() {
        let root = scratch("all");
        let data = root.join("data");
        for remove_data in [false, true] {
            let backend = alpha(&data);
            let env = env_of(&root.join("state"));
            let removed = workspace(&backend, "alpha", remove_data, &env)
                .await
                .unwrap();
            assert_eq!(removed.workspace.container, "1");
            assert_eq!(
                removed.git_volume,
                VolumeGone::Removed("brood-git-alpha".into())
            );
            let calls = backend.calls.lock().unwrap().clone();
            let label = data.join("alpha").display().to_string();
            if remove_data {
                assert_eq!(
                    removed.claude_data,
                    Some(DataGone::Removed {
                        folder: Some(data.join("alpha")),
                        volume: Some("brood-claude-alpha".into()),
                    })
                );
                assert!(!data.join("alpha").exists());
                assert!(!data.join("alpha.brood-source").exists());
                let expected = [
                    "remove 1",
                    "remove volume brood-git-alpha",
                    "remove volume brood-claude-alpha",
                ];
                assert_eq!(calls, expected);
            } else {
                assert_eq!(removed.claude_data, Some(DataGone::Kept(label)));
                assert!(data.join("alpha/projects/t.jsonl").exists());
                assert_eq!(calls, ["remove 1", "remove volume brood-git-alpha"]);
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_removal_whose_data_cannot_be_removed_returns_what_went_after_gits_volume() {
        let root = scratch("data-fails");
        let data = root.join("data");
        let backend = alpha(&data);
        let locked = data.join("alpha/projects");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Where the test runs as root, the mode does not hold, and nothing fails.
        let holds = std::fs::write(locked.join("probe"), "").is_err();
        let env = env_of(&root.join("state"));
        let removed = workspace(&backend, "alpha", true, &env).await;
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        if !holds {
            assert!(removed.is_ok(), "{removed:?}");
            return;
        }
        let Err(Failed::Data(left)) = removed else {
            panic!("a failed removal of data: {removed:?}");
        };
        assert_eq!(left.workspace.name, "alpha");
        assert_eq!(left.workspace.container, "1");
        assert_eq!(
            left.git_volume,
            VolumeGone::Removed("brood-git-alpha".into())
        );
        let text = left.to_string();
        assert!(
            text.starts_with("the container of 'alpha' is removed, its data of Claude Code not: "),
            "{text}"
        );
        // The data's volume stays with its folder.
        let calls = backend.calls.lock().unwrap().clone();
        assert_eq!(calls, ["remove 1", "remove volume brood-git-alpha"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_fault_of_gits_volume_stops_nothing_of_the_removal() {
        let root = scratch("git-fails");
        let data = root.join("data");
        let mut backend = alpha(&data);
        backend.remove_volume_fails = Some("volume is in use".into());
        let env = env_of(&root.join("state"));
        let removed = workspace(&backend, "alpha", false, &env).await.unwrap();
        assert!(
            matches!(&removed.git_volume, VolumeGone::Stays { volume, .. } if volume == "brood-git-alpha"),
            "{removed:?}"
        );
        assert!(matches!(removed.claude_data, Some(DataGone::Kept(_))));
        let _ = std::fs::remove_dir_all(&root);
    }

    // Verifies: SEC-host-display-for-workspace G-28
    #[tokio::test]
    async fn the_display_cookie_goes_from_the_state_folder_of_the_env_closure() {
        let root = scratch("cookie");
        let backend = alpha(&root.join("data"));
        let env = env_of(&root.join("state"));
        let state = crate::display::state_dir(&env).unwrap();
        let cookie = crate::display::cookie_file(&state, "alpha");
        std::fs::create_dir_all(cookie.parent().unwrap()).unwrap();
        std::fs::write(&cookie, "cookie").unwrap();
        workspace(&backend, "alpha", false, &env).await.unwrap();
        assert!(!cookie.exists(), "{} stays", cookie.display());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn the_file_of_the_current_workspace_follows_the_env_closure() {
        let root = scratch("current");
        let data = root.join("data");
        let file = root.join("state/brood/current");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "alpha\n").unwrap();
        let backend = alpha(&data);
        let env = env_of(&root.join("state"));
        workspace(&backend, "alpha", false, &env).await.unwrap();
        assert!(!file.exists(), "the file the closure names goes");
        // Without a state folder and a `HOME`, nothing is removed.
        let backend = alpha(&data);
        let none = |_: &str| None;
        let failed = workspace(&backend, "alpha", false, &none).await;
        assert!(matches!(failed, Err(Failed::Unplaced(_))), "{failed:?}");
        assert!(backend.calls.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_kept_folder_goes_with_its_volume_and_a_held_one_is_refused() {
        let root = scratch("kept");
        let data = root.join("data");
        let backend = alpha(&data);
        let held = kept(&backend, &data, "alpha").await;
        assert!(matches!(held, Err(KeptFailed::Held(_))), "{held:?}");
        assert!(data.join("alpha").exists());
        backend.containers.lock().unwrap().clear();
        let gone = kept(&backend, &data, "alpha").await.unwrap();
        assert_eq!(
            gone,
            KeptGone {
                folder: Some(data.join("alpha")),
                volume: Some("brood-claude-alpha".into()),
            }
        );
        assert!(!data.join("alpha").exists());
        assert_eq!(
            *backend.calls.lock().unwrap(),
            ["remove volume brood-claude-alpha"]
        );
        let unknown = kept(&backend, &data, "alpha").await;
        assert!(
            matches!(unknown, Err(KeptFailed::Unknown(_))),
            "{unknown:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
