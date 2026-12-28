//! The rules of a mount from the host, in one step and one order for each source of a start: a
//! local folder, a clone in the volume, and a clone in a host folder. Each rule keeps its ADR and
//! its refusal, and no other module calls one. Over the Definition's `workspaceMount` and `mounts`,
//! `Checking::check` runs, in this order:
//!
//! 1. the engine's socket, left out or refused (SEC-engine-socket-kept-out);
//! 2. the home's rule (SEC-home-via-workspace-and-logins);
//! 3. the seed of Claude Code's plugins (OPS-claude-data-kept-per-workspace);
//! 4. the logins, which leave out the Definition's mounts of a login and add Brood's own
//!    (SEC-logins-host-or-none-chosen §3, §4), and git's configuration
//!    (SEC-git-config-in-a-volume);
//! 5. for a Git URL, what it asks of the host (SEC-host-access-asked-each-start §4).
//!
//! Then, for a Git URL, `reaches_clones` judges the mounts against the clones of other repositories
//! (SEC-logins-host-or-none-chosen §17). The Features' mounts are known only once the Features are
//! fetched; `features` judges them by the same rules, with Brood's own mounts of the logins
//! (API-definition-subset-grown-by-adrs §11). A container that exists is judged by `existing`, and
//! a source that moved since the check by `moved`. Each read of the host runs within the start's
//! budget (API-host-folder-reads-bounded §2).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use brood_devcontainer::{Definition, Mount};

use crate::bounded::Budget;
use crate::claude::{self, Login, Shared};
use crate::clones;
use crate::git;
use crate::host_access::{self, Allowed, HostAccess};
use crate::logins::Logins;
use crate::paths::{as_the_kernel, by_its_text};
use crate::settings::Filled;
use crate::workspace::Trust;
use crate::{Backend, CoreError};

/// What the check gives: the logins the Workspace gets, its git configuration, and what a Git URL
/// asks of the host.
pub(crate) type Checked = (Shared, crate::git_config::Given, Option<HostAccess>);

/// The host's variables the rules read, which a check on a thread of its own takes along.
fn variables() -> Vec<&'static str> {
    let named = [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_RUNTIME_DIR",
        "DOCKER_HOST",
    ];
    let logins = Login::ALL
        .into_iter()
        .flat_map(|l| std::iter::once(l.variable()).chain(l.token_variables().iter().copied()));
    named.into_iter().chain(logins).collect()
}

/// The values of `variables` in `env`, as an environment that crosses a thread.
fn snapshot(
    env: &dyn Fn(&str) -> Option<String>,
) -> impl Fn(&str) -> Option<String> + Send + 'static {
    let values: HashMap<&'static str, String> = variables()
        .into_iter()
        .filter_map(|name| Some((name, env(name)?)))
        .collect();
    move |name: &str| values.get(name).cloned()
}

/// Judges the mounts of the Features of a Git URL's Workspace by the rules of a mount from the
/// host: a Feature mounts no host path (API-definition-subset-grown-by-adrs §11), which
/// `brood-devcontainer` refuses as it reads the Feature, and no other repository's clone in the
/// volume, which this refuses; `own` is the subfolder of the own clone in the volume
/// (SEC-logins-host-or-none-chosen §17).
pub(crate) fn features(mounts: &[Mount], own: Option<&str>) -> Result<(), CoreError> {
    if let Some(mount) = mounts.iter().find(|m| crate::host_path(m).is_some()) {
        return Err(CoreError::Workspace(format!(
            "a Feature mounts the host path {} at {}, which brood takes from no Feature",
            mount.source.as_deref().unwrap_or_default(),
            mount.target
        )));
    }
    refuse_volume_of_clones(mounts, own)
}

/// Refuses the start of a container that exists by the home's rule over each of its binds, Brood's
/// own passing (SEC-home-via-workspace-and-logins §4, §5).
pub(crate) fn existing(
    held: &crate::home::Held,
    name: &str,
    definition: &Path,
    binds: &[(String, String)],
    workspace: Option<&Path>,
    claude_data: Option<&Path>,
) -> Result<(), CoreError> {
    held.refuse(name, definition, binds, workspace, claude_data)
}

/// Refuses the create of a new container by the home's rule over each of its `mounts`, every source
/// of the start among them: the Definition's, the Features', the logins', and the display's.
/// Brood's own pass (SEC-home-via-workspace-and-logins §4).
pub(crate) fn new_container(
    held: &crate::home::Held,
    name: &str,
    definition: &Definition,
    (mounts, labels): (&[Mount], &HashMap<String, String>),
) -> Result<(), CoreError> {
    let binds: Vec<(String, String)> = mounts
        .iter()
        .filter_map(|m| Some((crate::host_path(m)?.display().to_string(), m.target.clone())))
        .collect();
    let workspace = crate::host_path(&definition.workspace_mount);
    let claude_data = crate::labels::Kept::listed(labels)
        .claude_data
        .filter(|p| !p.as_os_str().is_empty());
    held.refuse_new(
        name,
        &definition.file,
        &binds,
        workspace,
        claude_data.as_deref(),
    )
}

/// Refuses a mount of `definition` whose source leads elsewhere since the check
/// (SEC-host-access-asked-each-start §4).
pub(crate) fn moved(definition: &Definition) -> Result<(), CoreError> {
    host_access::refuse_moved(definition)
}

fn refuse(message: String) -> CoreError {
    CoreError::Workspace(message)
}

/// Where the clone of a Git URL's Workspace lies.
pub(crate) enum Own<'a> {
    /// In the volume `dc-projects`, at this subpath.
    Volume(&'a str),
    /// In this folder of the host.
    Folder(&'a Path),
}

/// Refuses a mount of `mounts` that reaches another clone in the volume: each mount of the volume
/// but the one of the own clone, whose whole subfolder it names. One below that is refused too,
/// since the engine follows a link there into another clone
/// (SEC-logins-host-or-none-chosen §17).
pub(crate) fn refuse_volume_of_clones<'a>(
    mounts: impl IntoIterator<Item = &'a crate::Mount>,
    own: Option<&str>,
) -> Result<(), CoreError> {
    for mount in mounts {
        let of_clones =
            mount.kind == crate::MountKind::Volume && mount.source.as_deref() == Some(git::VOLUME);
        if of_clones && (own.is_none() || mount.subpath.as_deref() != own) {
            return Err(refuse(format!(
                "the mount {} → {} reaches the place of other repositories' clones; a Git URL's \
                  Workspace gets its own clone alone, so drop that mount",
                git::VOLUME,
                mount.target
            )));
        }
    }
    Ok(())
}

/// Why a Git URL's `definition` reaches the clones of other repositories, where a mount of it does:
/// in the volume, and by a path of the host, whatever the logins. There, that is another recorded
/// clone, a folder that holds the own one, where the next clone may land, and the folder the
/// settings clone into (SEC-logins-host-or-none-chosen §17).
/// The reads of the host run within `budget`, named by `folder`; the engine's list of volumes is
/// read before, outside it (API-host-folder-reads-bounded §2).
pub(crate) async fn reaches_clones<B: Backend>(
    backend: &B,
    (budget, folder): (&Budget, &Path),
    definition: &Definition,
    brood_mounts: &[Mount],
    own: Own<'_>,
    filled: &Filled,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<Option<String>, CoreError> {
    let mounts = || std::iter::once(&definition.workspace_mount).chain(&definition.mounts);
    let (subpath, own) = match own {
        Own::Volume(name) => (Some(name), None),
        Own::Folder(folder) => (None, Some(folder)),
    };
    let named = |why: String| Some(format!("{}: {why}", definition.file.display()));
    if let Err(e) = refuse_volume_of_clones(mounts(), subpath) {
        return Ok(named(e.to_string()));
    }
    // Each mount from the host, read by its text and as the kernel resolves it, since an engine
    // may bind either (SEC-home-via-workspace-and-logins §2).
    // The logins' own mounts reach none either.
    let judged = || mounts().chain(brood_mounts);
    let sources: Vec<(usize, PathBuf)> = judged()
        .enumerate()
        .filter_map(|(at, m)| Some((at, crate::host_path(m)?.to_path_buf())))
        .collect();
    if sources.is_empty() {
        return Ok(None);
    }
    let volume = backend.volumes().await?.into_iter();
    let volume = volume.filter(|v| v.name == git::VOLUME && !v.mountpoint.is_empty());
    let volume: Vec<PathBuf> = volume.map(|v| PathBuf::from(v.mountpoint)).collect();
    let env = snapshot(env);
    let clones_in = filled.clones_in.clone();
    let own = own.map(Path::to_path_buf);
    let reached = budget
        .read(folder, move |_| {
            // What lies in the own clone reaches no other.
            let paths: Vec<(usize, PathBuf)> = sources
                .iter()
                .flat_map(|(at, source)| {
                    let readings = [by_its_text(source), as_the_kernel(source)];
                    readings.into_iter().map(move |path| (*at, path))
                })
                .filter(|(_, path)| !own.as_ref().is_some_and(|own| path.starts_with(own)))
                .collect();
            let clones: Vec<PathBuf> = clones::folders(&env)?
                .into_iter()
                .chain(volume)
                .chain(clones_in)
                .chain(own)
                .map(|folder| as_the_kernel(&folder))
                .collect();
            Ok(paths.into_iter().find_map(|(at, path)| {
                let reaches = |c: &&PathBuf| path.starts_with(c) || c.starts_with(&path);
                clones.iter().find(reaches).map(|clone| (at, clone.clone()))
            }))
        })
        .await?;
    let reached = reached.and_then(|(at, clone)| Some((judged().nth(at)?, clone)));
    Ok(reached.and_then(|(mount, clone)| {
        named(format!(
            "the mount {} → {} reaches the place of other repositories' clones ({}); a Git URL's \
             Workspace gets its own clone alone, so drop that mount",
            mount.source.as_deref().unwrap_or_default(),
            mount.target,
            clone.display()
        ))
    }))
}

/// What the check of a Definition knows of its start: the host's environment, the variables of a
/// login the Definition read, the logins chosen and why, and for a Git URL's Definition what the
/// start allows of the host.
pub(crate) struct Checking<'a> {
    pub(crate) env: &'a dyn Fn(&str) -> Option<String>,
    pub(crate) read: Vec<String>,
    pub(crate) chosen: (&'a Logins, &'a Trust),
    /// The git configuration the Workspace gets, and the git profiles of the settings
    /// (SEC-git-config-in-a-volume §2).
    pub(crate) git: (
        crate::git_config::Git,
        &'a BTreeMap<String, crate::git_config::Profile>,
    ),
    pub(crate) allowed: Option<&'a Allowed>,
    /// The folder `claude.dataFolder` names, where it names one
    /// (OPS-claude-data-kept-per-workspace §1).
    pub(crate) data: Option<&'a Path>,
}

impl Checking<'_> {
    /// Checks `definition` by the same steps for every source, before the engine creates anything
    /// for the Workspace, and leaves out what Brood replaces: the engine's socket and the
    /// Definition's own mounts of a login. Gives the logins the Workspace gets and, for a Git URL's
    /// Definition whose clone lies at `clone` on the host, or in the volume without one, what it
    /// asks of the host beyond what the start allows (SEC-logins-host-or-none-chosen §3, §4,
    /// SEC-engine-socket-kept-out, SEC-host-access-asked-each-start §4). Refuses a mount of the
    /// home, whatever the logins and the start allow (SEC-home-via-workspace-and-logins). The rules
    /// run in the order of this module's head.
    pub(crate) fn check(
        &self,
        definition: &mut Definition,
        clone: Option<&Path>,
    ) -> Result<Checked, CoreError> {
        let (choice, trust) = self.chosen;
        crate::workspace::check_env_names(definition)?;
        // The socket's mount is left out first, so that the logins do not judge it.
        crate::socket::leave_out_engine_socket(definition, self.env)?;
        // The home before the logins: no choice of logins lifts its refusal, so none is offered.
        let data = self
            .data
            .map(Path::to_path_buf)
            .or_else(|| crate::claude_data::default_folder(self.env));
        crate::home::refuse(definition, self.env, clone, data.as_deref())?;
        crate::claude_data::refuse_seed(definition)?;
        self.refuse_logins(definition)
            .map_err(|e| trust.explain(e))?;
        let mut logins =
            claude::apply(definition, self.env, choice).map_err(|e| trust.explain(e))?;
        // The logins' own mounts reach no socket either.
        crate::socket::refuse_brood_mounts(&logins.mounts, self.env)?;
        // Where the Workspace gets Claude Code's login, its data lies in a folder of its own over
        // the host's folder (OPS-claude-data-kept-per-workspace §1, §4).
        if let Some((host, target)) = logins.claude_base.clone() {
            logins.claude_data = Some(crate::claude_data::Data {
                folder: crate::claude_data::folder_of(self.data, self.env)?,
                host,
                target,
            });
        }
        // git's configuration and `gh` as its helper, beside the logins
        // (SEC-git-config-in-a-volume §9, §10, §11).
        let gh = choice.gives(Login::Gh);
        let git = crate::git_config::apply(definition, (&self.git.0, self.git.1), gh)?;
        let Some(allowed) = self.allowed else {
            return Ok((logins, git, None));
        };
        host_access::refuse_unfollowed(definition)?;
        Ok((logins, git, host_access::beyond(definition, clone, allowed)))
    }

    /// What `check` needs, owned, so that it runs on a thread of a bounded read: the host's
    /// variables the rules read are taken now.
    pub(crate) fn owned(&self) -> Owned {
        Owned {
            env: Box::new(snapshot(self.env)),
            read: self.read.clone(),
            chosen: (self.chosen.0.clone(), self.chosen.1.clone()),
            git: (self.git.0.clone(), self.git.1.clone()),
            allowed: self.allowed.cloned(),
            data: self.data.map(Path::to_path_buf),
        }
    }

    /// Refuses `definition` where it read a variable of a login it does not get, before the engine
    /// creates anything for the Workspace, naming each login that such a variable holds. A mount
    /// that reaches a login was refused before, by the home's rule
    /// (SEC-home-via-workspace-and-logins).
    fn refuse_logins(&self, definition: &Definition) -> Result<(), CoreError> {
        let read = &self.read;
        let Some(name) = read.first() else {
            return Ok(());
        };
        let of = |login: &Login| {
            read.iter()
                .any(|n| login.token_variables().contains(&n.as_str()))
        };
        Err(CoreError::Logins {
            logins: Login::ALL.into_iter().filter(of).collect(),
            message: format!(
                "{}: ${{localEnv:{name}}} reads a login of the host, which this Workspace does not \
                 get; --logins (logins in the API) names the logins it gets, with `--logins host` \
                 the host's own; read the definition first",
                definition.file.display()
            ),
        })
    }
}

/// An environment of the host that crosses a thread.
type Environment = Box<dyn Fn(&str) -> Option<String> + Send>;

/// What `Checking` holds, owned.
pub(crate) struct Owned {
    env: Environment,
    read: Vec<String>,
    chosen: (Logins, Trust),
    git: (
        crate::git_config::Git,
        BTreeMap<String, crate::git_config::Profile>,
    ),
    allowed: Option<Allowed>,
    data: Option<PathBuf>,
}

impl Owned {
    /// `Checking::check`, its reads of the host within `budget`, named by `folder`
    /// (API-host-folder-reads-bounded §2; SEC-home-via-workspace-and-logins §2).
    pub(crate) async fn check_within(
        self,
        budget: &Budget,
        folder: &Path,
        definition: Definition,
        clone: Option<&Path>,
    ) -> Result<(Definition, Checked), CoreError> {
        let clone = clone.map(Path::to_path_buf);
        budget
            .read(folder, move |_| {
                let Self {
                    env,
                    read,
                    chosen: (choice, trust),
                    git: (git, profiles),
                    allowed,
                    data,
                } = self;
                let mut definition = definition;
                let checked = Checking {
                    env: &*env,
                    read,
                    chosen: (&choice, &trust),
                    git: (git, &profiles),
                    allowed: allowed.as_ref(),
                    data: data.as_deref(),
                }
                .check(&mut definition, clone.as_deref())?;
                Ok((definition, checked))
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-home-via-workspace-and-logins API-host-folder-reads-bounded
    use super::*;
    use crate::source_files::{before_tests, sources};
    use std::sync::Mutex;

    /// A scratch home with both logins, and a Workspace folder apart from it.
    fn scratch(case: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("brood-rules-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (home, folder) = (root.join("home"), root.join("src/alpha"));
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(home.join(".config/gh")).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        (as_the_kernel(&home), as_the_kernel(&folder))
    }

    fn definition(folder: &Path, mounts: &str) -> Definition {
        let text = format!(r#"{{ "image": "debian", "mounts": [ {mounts} ] }}"#);
        let file = folder.join(".devcontainer.json");
        brood_devcontainer::resolve(folder, &file, &text, &|_| None).unwrap()
    }

    #[test]
    fn the_check_reads_no_variable_of_the_host_that_its_thread_lacks() {
        let (home, folder) = scratch("variables");
        let home_text = home.display().to_string();
        let read = Mutex::new(Vec::new());
        let env = |name: &str| {
            read.lock().unwrap().push(name.to_string());
            (name == "HOME").then(|| home_text.clone())
        };
        let mounts = format!(r#""source={}/data,target=/d,type=bind""#, folder.display());
        let allowed = Allowed::default();
        let profiles = BTreeMap::new();
        for allowed in [None, Some(&allowed)] {
            let mut definition = definition(&folder, &mounts);
            Checking {
                env: &env,
                read: Vec::new(),
                chosen: (&Logins::HOST, &Trust::default()),
                git: (crate::git_config::Git::default(), &profiles),
                allowed,
                data: None,
            }
            .check(&mut definition, Some(&folder))
            .unwrap();
        }
        let known = variables();
        let read = read.lock().unwrap();
        assert!(!read.is_empty());
        let unknown: Vec<_> = read
            .iter()
            .filter(|n| !known.contains(&n.as_str()))
            .collect();
        assert!(unknown.is_empty(), "{unknown:?}");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[tokio::test]
    async fn the_check_within_a_budget_refuses_as_the_check_does() {
        let (home, folder) = scratch("within");
        let home_text = home.display().to_string();
        let env = move |name: &str| (name == "HOME").then(|| home_text.clone());
        let profiles = BTreeMap::new();
        let checking = |definition: &Definition| {
            let owned = Checking {
                env: &env,
                read: Vec::new(),
                chosen: (&Logins::HOST, &Trust::default()),
                git: (crate::git_config::Git::default(), &profiles),
                allowed: None,
                data: None,
            }
            .owned();
            (owned, definition.clone())
        };
        let budget = Budget::default();
        let into_home = format!(r#""source={}/.ssh,target=/s,type=bind""#, home.display());
        let (owned, refused) = checking(&definition(&folder, &into_home));
        let error = owned
            .check_within(&budget, &folder, refused, Some(&folder))
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        let (owned, passes) = checking(&definition(&folder, ""));
        let (_, (logins, _, _)) = owned
            .check_within(&budget, &folder, passes, Some(&folder))
            .await
            .unwrap();
        assert!(!logins.mounts.is_empty());
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[tokio::test]
    async fn a_source_reaches_other_clones_where_the_kernel_resolves_it_there() {
        // `<folder>/l/..`, with `l` a link to a clone's folder: its text names the Workspace's
        // own folder, the kernel the folder the settings clone into.
        let (home, folder) = scratch("clones");
        let clones = home.parent().unwrap().join("clones");
        std::fs::create_dir_all(clones.join("other")).unwrap();
        std::os::unix::fs::symlink(clones.join("other"), folder.join("l")).unwrap();
        let mounts = format!(r#""source={}/l/..,target=/c,type=bind""#, folder.display());
        let definition = definition(&folder, &mounts);
        let filled = Filled {
            clones_in: Some(clones.clone()),
            ..Filled::default()
        };
        let home_text = home.display().to_string();
        let env = move |name: &str| (name == "HOME").then(|| home_text.clone());
        let backend = crate::fake::FakeBackend::default();
        let budget = Budget::default();
        let own = Own::Folder(&folder);
        let why = reaches_clones(
            &backend,
            (&budget, &folder),
            &definition,
            &[],
            own,
            &filled,
            &env,
        )
        .await
        .unwrap()
        .unwrap();
        assert!(
            why.contains("reaches the place of other repositories' clones"),
            "{why}"
        );
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    /// The check of a start of `folder` under the host's logins, with `env`.
    fn checked(folder: &Path, env: &dyn Fn(&str) -> Option<String>) -> Result<Checked, CoreError> {
        let profiles = BTreeMap::new();
        Checking {
            env,
            read: Vec::new(),
            chosen: (&Logins::HOST, &Trust::default()),
            git: (crate::git_config::Git::default(), &profiles),
            allowed: None,
            data: None,
        }
        .check(&mut definition(folder, ""), Some(folder))
    }

    /// An environment of `vars`.
    fn env_of(vars: Vec<(&'static str, String)>) -> impl Fn(&str) -> Option<String> {
        move |name: &str| {
            vars.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
        }
    }

    #[test]
    fn a_logins_mount_that_holds_the_engines_socket_is_refused() {
        let (home, folder) = scratch("login-socket");
        let claude = home.parent().unwrap().join("claude");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::write(claude.join("docker.sock"), "").unwrap();
        let env = env_of(vec![
            ("HOME", home.display().to_string()),
            ("CLAUDE_CONFIG_DIR", claude.display().to_string()),
            (
                "DOCKER_HOST",
                format!("unix://{}/docker.sock", claude.display()),
            ),
        ]);
        let error = checked(&folder, &env).unwrap_err().to_string();
        assert!(
            error.contains("reaches the container engine's socket"),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[tokio::test]
    async fn a_logins_mount_in_the_place_of_other_clones_is_refused() {
        let (home, folder) = scratch("login-clones");
        let clones = home.parent().unwrap().join("clones");
        std::fs::create_dir_all(clones.join("other/claude")).unwrap();
        let env = env_of(vec![
            ("HOME", home.display().to_string()),
            (
                "CLAUDE_CONFIG_DIR",
                clones.join("other/claude").display().to_string(),
            ),
        ]);
        let (logins, _, _) = checked(&folder, &env).unwrap();
        let filled = Filled {
            clones_in: Some(clones.clone()),
            ..Filled::default()
        };
        let backend = crate::fake::FakeBackend::default();
        let budget = Budget::default();
        let definition = definition(&folder, "");
        let read = (&budget, folder.as_path());
        let own = || Own::Folder(&folder);
        let none = reaches_clones(&backend, read, &definition, &[], own(), &filled, &env).await;
        assert_eq!(none.unwrap(), None);
        let why = reaches_clones(
            &backend,
            read,
            &definition,
            &logins.mounts,
            own(),
            &filled,
            &env,
        )
        .await
        .unwrap()
        .unwrap();
        assert!(
            why.contains("reaches the place of other repositories' clones"),
            "{why}"
        );
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn a_logins_mount_into_another_workspaces_data_is_refused_before_the_create() {
        // `CLAUDE_CONFIG_DIR` leads into the data folder of the Workspace `beta`. A pin of the rule
        // alone: a start refuses this input earlier, at `claude_data::folder_of`, and the tests of
        // a start in `workspace.rs` and `rebuild.rs` give one only this check refuses.
        let (home, folder) = scratch("login-data");
        let beta = home.join(".local/share/brood/claude/beta");
        std::fs::create_dir_all(&beta).unwrap();
        let env = env_of(vec![
            ("HOME", home.display().to_string()),
            ("CLAUDE_CONFIG_DIR", beta.display().to_string()),
        ]);
        let held =
            crate::home::Held::of(&env).with_data(Some(&home.join(".local/share/brood/claude")));
        let definition = definition(&folder, "");
        let bind = |source: &Path, target: &str| Mount {
            kind: brood_devcontainer::MountKind::Bind,
            source: Some(source.display().to_string()),
            target: target.into(),
            read_only: false,
            subpath: None,
            tmpfs: Default::default(),
        };
        let labels = HashMap::new();
        let mut mounts = vec![bind(&folder, "/workspaces/alpha")];
        // The Workspace folder and Brood's own mount of `gh`'s `hosts.yml` pass (clause 4).
        let hosts = home.join(".config/gh/hosts.yml");
        mounts.push(bind(&hosts, "/home/u/.config/gh/hosts.yml"));
        new_container(&held, "alpha", &definition, (&mounts, &labels)).unwrap();
        mounts.push(bind(&beta, "/home/u/.claude"));
        let error = new_container(&held, "alpha", &definition, (&mounts, &labels))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("the new container of 'alpha' would bind"),
            "{error}"
        );
        assert!(
            error.contains(&format!("{} → /home/u/.claude", beta.display())),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn a_features_mount_of_a_host_path_or_of_another_clone_is_refused() {
        let mount = |kind, source: &str, subpath: Option<&str>| Mount {
            kind,
            source: Some(source.into()),
            target: "/m".into(),
            read_only: false,
            subpath: subpath.map(String::from),
            tmpfs: Default::default(),
        };
        use brood_devcontainer::MountKind::{Bind, Volume};
        assert!(features(&[mount(Volume, "cache", None)], Some("hello")).is_ok());
        assert!(features(&[mount(Volume, git::VOLUME, Some("hello"))], Some("hello")).is_ok());
        for refused in [
            mount(Bind, "/home/me", None),
            mount(Volume, "/srv/data", None),
            mount(Volume, git::VOLUME, Some("other")),
        ] {
            assert!(
                features(std::slice::from_ref(&refused), Some("hello")).is_err(),
                "{refused:?}"
            );
        }
    }

    #[test]
    fn no_other_module_calls_a_rule_of_a_mount_from_the_host() {
        // Each rule, as a call names it, and the module that holds it.
        let rules = [
            ("leave_out_engine_socket(", "socket.rs"),
            ("refuse_brood_mounts(", "socket.rs"),
            ("refuse_new(", "home.rs"),
            ("home::refuse(", "home.rs"),
            ("held.refuse(", "home.rs"),
            ("refuse_seed(", "claude_data.rs"),
            ("refuse_unfollowed(", "host_access.rs"),
            ("host_access::beyond(", "host_access.rs"),
            ("refuse_moved(", "host_access.rs"),
            ("refuse_volume_of_clones(", "mount_rules.rs"),
        ];
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        for file in sources(&src) {
            let name = file.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&file).unwrap();
            let text = before_tests(&text);
            let plain: String = text.chars().filter(|c| !c.is_whitespace()).collect();
            for (rule, holder) in rules {
                if name != "mount_rules.rs" && name != holder && plain.contains(rule) {
                    found.push(format!("{} calls {rule}", file.display()));
                }
            }
        }
        assert!(found.is_empty(), "{found:#?}");
    }
}
