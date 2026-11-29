//! The agent configuration of a Workspace: whether it shares the host's `~/.claude` as its
//! Definition mounts it, or holds a folder of its own (SEC-claude-config-shared-by-default).

use std::path::{Component, Path, PathBuf};

use brood_devcontainer::{Definition, Mount, MountKind};

use crate::CoreError;

/// The label that records how a Workspace holds its agent configuration (§7).
pub const LABEL: &str = "brood.claude";
/// Where an isolated configuration lies in a container whose Definition names no place for it
/// (§5).
pub const DEFAULT_TARGET: &str = "/brood/claude";
/// The variable that tells Claude Code where its configuration lies.
pub const CONFIG_VARIABLE: &str = "CLAUDE_CONFIG_DIR";

/// How a Workspace holds its agent configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sharing {
    /// A mount of its Definition reaches the host's `~/.claude`.
    Shared,
    /// It holds a folder of its own, at the user's request.
    Isolated,
    /// Neither: whatever the container keeps itself.
    None,
}

impl Sharing {
    /// The value of the label.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Isolated => "isolated",
            Self::None => "none",
        }
    }
}

/// The mounts and environment of a Workspace once its agent configuration is arranged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arranged {
    pub sharing: Sharing,
    /// The workspace mount first, then the Definition's mounts, as isolation leaves them.
    pub mounts: Vec<Mount>,
    /// Variables isolation adds to the container's environment.
    pub env: Vec<(String, String)>,
    /// The host folder of an isolated configuration, which `brood up` creates.
    pub folder: Option<PathBuf>,
}

impl Arranged {
    pub fn is_isolated(&self) -> bool {
        self.sharing == Sharing::Isolated
    }
}

/// The host's `~/.claude`: the folder the host's `CLAUDE_CONFIG_DIR` names, otherwise
/// `$HOME/.claude` (§4). `None` where neither variable is set.
pub fn host_config(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name| env(name).filter(|v| !v.is_empty());
    set(CONFIG_VARIABLE)
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|home| Path::new(&home).join(".claude")))
}

/// The host folder of the isolated configuration of the Workspace `name`:
/// `$XDG_STATE_HOME/brood/claude/<name>`, otherwise `~/.local/state/brood/claude/<name>` (§5).
pub fn isolated_folder(
    env: &dyn Fn(&str) -> Option<String>,
    name: &str,
) -> Result<PathBuf, CoreError> {
    let set = |name| env(name).filter(|v| !v.is_empty());
    let state = match set("XDG_STATE_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => Path::new(&set("HOME").ok_or_else(|| {
            CoreError::Workspace(
                "neither XDG_STATE_HOME nor HOME is set, so brood has no place for an isolated \
                 Claude configuration"
                    .into(),
            )
        })?)
        .join(".local")
        .join("state"),
    };
    Ok(state.join("brood").join("claude").join(name))
}

/// How one path lies to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Relation {
    Same,
    Inside,
    Holds,
    Apart,
}

/// `path` with its symbolic links resolved where it exists, otherwise as written without `.`.
fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        path.components()
            .filter(|c| *c != Component::CurDir)
            .collect()
    })
}

fn relation(path: &Path, to: &Path) -> Relation {
    if path == to {
        Relation::Same
    } else if path.starts_with(to) {
        Relation::Inside
    } else if to.starts_with(path) {
        Relation::Holds
    } else {
        Relation::Apart
    }
}

/// How the bind mount `mount` lies to the host's configuration `host`.
fn reach(mount: &Mount, host: Option<&Path>) -> Relation {
    match (mount.kind, &mount.source, host) {
        (MountKind::Bind, Some(source), Some(host)) => {
            relation(&resolved(Path::new(source)), &resolved(host))
        }
        _ => Relation::Apart,
    }
}

fn describe(mount: &Mount) -> String {
    format!(
        "{} → {}",
        mount.source.as_deref().unwrap_or("(none)"),
        mount.target
    )
}

/// Arranges the agent configuration of the Workspace `name` from its Definition, the host's
/// `~/.claude` and its isolated folder found through `env`: as the Definition mounts it, or
/// isolated where `isolate` asks for it (§1, §2, §5, §6). Refuses, before any call to the engine,
/// a mount that isolation cannot keep away from the host's configuration.
pub fn arrange(
    definition: &Definition,
    name: &str,
    isolate: bool,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Arranged, CoreError> {
    let host = host_config(env);
    let host = host.as_deref();
    let mut all = vec![definition.workspace_mount.clone()];
    all.extend(definition.mounts.iter().cloned());
    if !isolate {
        // A mount that holds the host's configuration reaches it as well as one of it.
        let shared = all.iter().any(|m| reach(m, host) != Relation::Apart);
        return Ok(Arranged {
            sharing: if shared {
                Sharing::Shared
            } else {
                Sharing::None
            },
            mounts: all,
            env: Vec::new(),
            folder: None,
        });
    }

    let folder = isolated_folder(env, name)?;
    let refuse = |mount: &Mount, index: usize, why: &str| {
        let which = if index == 0 {
            format!("the workspace mount {}", describe(mount))
        } else {
            format!("the mount {}", describe(mount))
        };
        CoreError::Workspace(format!(
            "{}: {which} {why} the host's Claude configuration {}, which --isolate-claude keeps \
             out of the Workspace; drop that mount, or start the Workspace without \
             --isolate-claude",
            definition.file.display(),
            host.map(|h| h.display().to_string()).unwrap_or_default()
        ))
    };
    let mut mounts = Vec::new();
    let mut replaced = false;
    for (index, mount) in all.into_iter().enumerate() {
        match reach(&mount, host) {
            Relation::Holds => return Err(refuse(&mount, index, "holds")),
            Relation::Same | Relation::Inside if index == 0 => {
                return Err(refuse(&mount, index, "lies in"));
            }
            Relation::Same => {
                replaced = true;
                mounts.push(Mount {
                    source: Some(folder.display().to_string()),
                    read_only: false,
                    ..mount
                });
            }
            Relation::Inside => {}
            Relation::Apart => mounts.push(mount),
        }
    }
    let mut env = Vec::new();
    if !replaced {
        let target = match definition.container_env.get(CONFIG_VARIABLE) {
            Some(target) if !target.is_empty() => target.clone(),
            _ => {
                env.push((CONFIG_VARIABLE.to_string(), DEFAULT_TARGET.to_string()));
                DEFAULT_TARGET.to_string()
            }
        };
        mounts.push(Mount {
            kind: MountKind::Bind,
            source: Some(folder.display().to_string()),
            target,
            read_only: false,
        });
    }
    Ok(Arranged {
        sharing: Sharing::Isolated,
        mounts,
        env,
        folder: Some(folder),
    })
}

/// Creates the host folder of an isolated configuration, readable only by the user (§5).
pub fn create_folder(folder: &Path) -> Result<(), CoreError> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(CoreError::Io)?;
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)).map_err(CoreError::Io)
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-claude-config-shared-by-default
    use super::*;
    use std::collections::{BTreeMap, HashMap};

    fn bind(source: &str, target: &str) -> Mount {
        Mount {
            kind: MountKind::Bind,
            source: Some(source.into()),
            target: target.into(),
            read_only: false,
        }
    }

    fn definition(mounts: Vec<Mount>, env: &[(&str, &str)]) -> Definition {
        Definition {
            file: PathBuf::from("/src/alpha/.devcontainer/devcontainer.json"),
            name: None,
            image: "debian".into(),
            workspace_folder: "/workspaces/alpha".into(),
            workspace_mount: bind("/src/alpha", "/workspaces/alpha"),
            remote_user: None,
            container_user: None,
            container_env: env
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<BTreeMap<_, _>>(),
            remote_env: BTreeMap::new(),
            mounts,
        }
    }

    fn host(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name| vars.get(name).cloned()
    }

    const HOME: &[(&str, &str)] = &[("HOME", "/nonexistent/home/u")];
    const NUC_MOUNT: &str = "/nonexistent/home/u/.claude";

    #[test]
    fn the_hosts_configuration_is_claude_config_dir_or_home_dot_claude() {
        assert_eq!(
            host_config(&host(HOME)),
            Some(PathBuf::from("/nonexistent/home/u/.claude"))
        );
        assert_eq!(
            host_config(&host(&[("HOME", "/h"), ("CLAUDE_CONFIG_DIR", "/cfg")])),
            Some(PathBuf::from("/cfg"))
        );
        assert_eq!(host_config(&host(&[("CLAUDE_CONFIG_DIR", "")])), None);
    }

    #[test]
    fn without_isolation_the_definitions_mounts_stay_as_they_are() {
        let d = definition(vec![bind(NUC_MOUNT, "/home/vscode/.claude")], &[]);
        let arranged = arrange(&d, "alpha", false, &host(HOME)).unwrap();
        assert_eq!(arranged.sharing, Sharing::Shared);
        assert_eq!(arranged.mounts[1..], d.mounts[..]);
        assert!(arranged.env.is_empty() && arranged.folder.is_none());

        let plain = definition(vec![bind("/data", "/data")], &[]);
        let arranged = arrange(&plain, "alpha", false, &host(HOME)).unwrap();
        assert_eq!(arranged.sharing, Sharing::None);
        assert_eq!(arranged.mounts.len(), 2);
    }

    #[test]
    fn isolation_puts_the_own_folder_in_place_of_the_hosts() {
        let d = definition(
            vec![
                bind(NUC_MOUNT, "/home/vscode/.claude"),
                bind(
                    "/nonexistent/home/u/.claude/settings.json",
                    "/etc/claude.json",
                ),
                bind("/data", "/data"),
            ],
            &[("CLAUDE_CONFIG_DIR", "/home/vscode/.claude")],
        );
        let env = host(&[("HOME", "/nonexistent/home/u"), ("XDG_STATE_HOME", "/st")]);
        let arranged = arrange(&d, "alpha", true, &env).unwrap();
        assert_eq!(arranged.sharing, Sharing::Isolated);
        assert_eq!(
            arranged.folder,
            Some(PathBuf::from("/st/brood/claude/alpha"))
        );
        let shown: Vec<(Option<&str>, &str)> = arranged
            .mounts
            .iter()
            .map(|m| (m.source.as_deref(), m.target.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                (Some("/src/alpha"), "/workspaces/alpha"),
                (Some("/st/brood/claude/alpha"), "/home/vscode/.claude"),
                (Some("/data"), "/data"),
            ]
        );
        assert!(arranged.env.is_empty());
    }

    #[test]
    fn isolation_without_a_mount_uses_claude_config_dir_or_its_own_place() {
        let named = definition(vec![], &[("CLAUDE_CONFIG_DIR", "/cfg")]);
        let arranged = arrange(&named, "alpha", true, &host(HOME)).unwrap();
        let last = arranged.mounts.last().unwrap();
        assert_eq!(last.target, "/cfg");
        assert_eq!(
            last.source.as_deref(),
            Some("/nonexistent/home/u/.local/state/brood/claude/alpha")
        );
        assert!(arranged.env.is_empty());

        let bare = definition(vec![], &[]);
        let arranged = arrange(&bare, "alpha", true, &host(HOME)).unwrap();
        assert_eq!(arranged.mounts.last().unwrap().target, DEFAULT_TARGET);
        assert_eq!(
            arranged.env,
            [(CONFIG_VARIABLE.to_string(), DEFAULT_TARGET.to_string())]
        );
    }

    #[test]
    fn isolation_refuses_a_mount_that_holds_the_hosts_configuration() {
        let home = definition(vec![bind("/nonexistent/home/u", "/home/u")], &[]);
        let error = arrange(&home, "alpha", true, &host(HOME))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("the mount /nonexistent/home/u → /home/u holds"),
            "{error}"
        );
        let mut whole = definition(vec![], &[]);
        whole.workspace_mount = bind("/nonexistent/home/u", "/workspaces/u");
        let error = arrange(&whole, "u", true, &host(HOME))
            .unwrap_err()
            .to_string();
        assert!(error.contains("the workspace mount"), "{error}");
        // Without isolation the same definitions start as they are, and share the host's.
        let shared = arrange(&home, "alpha", false, &host(HOME)).unwrap();
        assert_eq!(shared.sharing, Sharing::Shared);
        assert_eq!(shared.mounts[1..], home.mounts[..]);
        let shared = arrange(&whole, "u", false, &host(HOME)).unwrap();
        assert_eq!(shared.sharing, Sharing::Shared);
    }

    #[test]
    fn a_link_to_the_hosts_configuration_counts_as_it() {
        let root = std::env::temp_dir().join(format!("brood-claude-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("home/.claude")).unwrap();
        std::os::unix::fs::symlink(root.join("home/.claude"), root.join("link")).unwrap();
        let d = definition(vec![bind(root.join("link").to_str().unwrap(), "/c")], &[]);
        let home = root.join("home").display().to_string();
        let vars = [("HOME", home.as_str())];
        let env = host(&vars);
        assert_eq!(
            arrange(&d, "alpha", false, &env).unwrap().sharing,
            Sharing::Shared
        );
        let isolated = arrange(&d, "alpha", true, &env).unwrap();
        assert!(
            isolated
                .mounts
                .iter()
                .all(|m| m.source.as_deref() != Some(root.join("link").to_str().unwrap()))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_own_folder_is_made_for_the_user_alone() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("brood-claude-mode-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("brood/claude/alpha");
        create_folder(&folder).unwrap();
        create_folder(&folder).unwrap();
        let mode = std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        let _ = std::fs::remove_dir_all(&root);
    }
}
