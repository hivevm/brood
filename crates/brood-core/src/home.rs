//! A Definition reaches the host user's home only through the Workspace folder and the logins
//! (SEC-home-via-workspace-and-logins).

use std::path::{Path, PathBuf};

use brood_devcontainer::{Definition, Mount};

use crate::CoreError;
use crate::claude::{Login, candidate_folders};
use crate::paths::{as_the_kernel, by_its_text};

/// The folders `brood` of the host user's configuration, cache, data, and state, each where the
/// host names one, by the same rules as the modules that keep them
/// (SEC-home-via-workspace-and-logins §3, §4).
fn brood_folders(env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    // The default of `claude.dataFolder` lies in it (OPS-claude-data-kept-per-workspace §1).
    let data = crate::xdg::data(env).map(|data| data.join("brood"));
    brood_folders_but_data(env)
        .into_iter()
        .chain(data)
        .collect()
}

/// The folders `brood` of the host user's configuration, cache, and state, which no data folder
/// of Claude Code may meet (OPS-claude-data-kept-per-workspace §1).
pub(crate) fn brood_folders_but_data(env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let cache = crate::host_copy::folder(crate::host_copy::Program::Claude, env)
        .and_then(|copies| copies.parent().map(Path::to_path_buf));
    let state = crate::display::state_dir(env);
    [crate::settings::folder(env), cache, state]
        .into_iter()
        .flatten()
        .collect()
}

/// The home `HOME` names, where it names an absolute path: Brood's own folders and the logins'
/// are found only from one, so a relative or empty one counts as unset (§2).
fn absolute_home(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    crate::xdg::home(env)
}

/// Whether `a` and `b` are one path, or one lies in the other.
pub(crate) fn overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// Refuses, before any call to the engine, the Workspace folder `workspace` where it is or holds
/// the home, or meets one of Brood's own folders or the host's folder of a login; and each mount
/// of `definition` from the host that lies in the home or holds it, but for one in the Workspace
/// folder, or that meets one of Brood's own folders or the host's folder of a login
/// (SEC-home-via-workspace-and-logins §1 to §4, §8). The mounts of a login that the logins left
/// leave out and name, those of a host's login folder itself, are not judged here (§4).
pub(crate) fn refuse(
    definition: &Definition,
    env: &dyn Fn(&str) -> Option<String>,
    workspace: Option<&Path>,
    data: Option<&Path>,
) -> Result<(), CoreError> {
    let file = definition.file.display();
    let home = absolute_home(env);
    // The host's login folders, whose mounts the logins leave out and name, and Brood's own.
    let logins: Vec<PathBuf> = Login::ALL
        .into_iter()
        .flat_map(|l| candidate_folders(l, env))
        .map(|f| as_the_kernel(&f))
        .collect();
    // The data folder of Claude Code that `claude.dataFolder` names, wherever it lies
    // (OPS-claude-data-kept-per-workspace §1).
    let own: Vec<PathBuf> = brood_folders(env)
        .iter()
        .chain(data.map(Path::to_path_buf).as_ref())
        .map(|f| as_the_kernel(f))
        .chain(logins.iter().cloned())
        .collect();
    let workspace = workspace.map(as_the_kernel);
    if let (Some(folder), Some(home)) = (&workspace, home.as_ref().map(|h| as_the_kernel(h))) {
        let why = if home.starts_with(folder) {
            Some(format!("is the home ({}) or holds it", home.display()))
        } else {
            own.iter()
                .find(|o| overlap(folder, o))
                .map(|o| format!("meets brood's own folder or a login's ({})", o.display()))
        };
        if let Some(why) = why {
            return Err(CoreError::Workspace(format!(
                "{file}: the Workspace folder {} {why}, which no Workspace may reach; start a \
                 project's folder in its place, out of the home or in it",
                folder.display()
            )));
        }
    }
    // The logins leave out a login's folder of `mounts` alone, never the Workspace's own mount;
    // one whose text names a login's folder and the kernel another folder is judged here.
    let left_out = |mount: &Mount| {
        crate::host_path(mount).is_some_and(|source| {
            logins.contains(&by_its_text(source)) && logins.contains(&as_the_kernel(source))
        })
    };
    let mounts = definition.mounts.iter().filter(|m| !left_out(m));
    for mount in std::iter::once(&definition.workspace_mount).chain(mounts) {
        let Some(why) = refused(mount, home.as_deref(), workspace.as_deref(), &own) else {
            continue;
        };
        return Err(CoreError::Workspace(format!(
            "{file}: the mount {} → {} {why}; no Workspace reaches the home but through its own \
             folder and its logins, and no choice of logins or --allow-host-path lifts that; \
             drop the mount, or move its folder out of the home",
            mount.source.as_deref().unwrap_or_default(),
            mount.target,
        )));
    }
    Ok(())
}

/// What the home's rule needs of the host to judge a container that exists, read where the start
/// is planned: the start itself reads no variable of the host (SEC-home-via-workspace-and-logins
/// §5).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    home: Option<PathBuf>,
    /// Brood's own folders and the host's login folders.
    own: Vec<PathBuf>,
    /// Brood's own mounts, which pass: `gh`'s `hosts.yml` alone, and the copy of git's
    /// configuration of a container from before the volume (§4; SEC-git-config-in-a-volume §17).
    /// Claude Code's folder passes only as the base of a container labelled `brood.claudeData`
    /// (OPS-claude-data-kept-per-workspace §12).
    brood_mounts: Vec<PathBuf>,
    /// The folder `brood/git`, whose git profiles' folders pass where a container from before the
    /// volume binds them at `/brood/git/profile` (SEC-git-config-in-a-volume §17).
    git: Option<PathBuf>,
    /// Brood's state folder, where the display's cookie of each Workspace lies, one file of its
    /// own (§4).
    pub(crate) state: Option<PathBuf>,
    /// The host's Claude Code folder, whose top-level entries Brood binds over the base
    /// (OPS-claude-data-kept-per-workspace §5, §6).
    claude: Option<PathBuf>,
}

impl Held {
    pub(crate) fn of(env: &dyn Fn(&str) -> Option<String>) -> Self {
        let logins = Login::ALL
            .into_iter()
            .flat_map(|l| candidate_folders(l, env));
        let hosts = Login::Gh.host_folder(env).map(|f| f.join(Login::Gh.file()));
        Self {
            home: absolute_home(env),
            own: brood_folders(env)
                .into_iter()
                .chain(logins)
                .map(|f| as_the_kernel(&f))
                .collect(),
            // The copy of the host's git configuration, which a container from before the volume
            // binds read-only (SEC-git-config-in-a-volume §17).
            // Claude Code's whole folder passes only as the base of a container of the layout
            // (OPS-claude-data-kept-per-workspace §12).
            brood_mounts: [hosts, crate::git_config::host_copy(env)]
                .into_iter()
                .flatten()
                .map(|f| as_the_kernel(&f))
                .collect(),
            git: crate::git_config::host_copy(env)
                .and_then(|host| host.parent().map(as_the_kernel)),
            state: crate::display::state_dir(env).map(|s| as_the_kernel(&s)),
            claude: Login::Claude.host_folder(env).map(|f| as_the_kernel(&f)),
        }
    }

    /// Whether one of `binds` (source, target) of a container binds from the folder `brood/git`:
    /// a container from before the volume of git's configuration (SEC-git-config-in-a-volume §17).
    pub(crate) fn binds_git(&self, binds: &[(String, String)]) -> bool {
        self.git.as_ref().is_some_and(|git| {
            binds
                .iter()
                .any(|(source, _)| by_its_text(Path::new(source)).starts_with(git))
        })
    }

    /// The host's Claude Code folder, its links resolved.
    pub(crate) fn claude(&self) -> Option<&Path> {
        self.claude.as_deref()
    }

    /// The same, with the data folder of Claude Code `data`, which counts as Brood's own
    /// (OPS-claude-data-kept-per-workspace §1).
    pub(crate) fn with_data(mut self, data: Option<&Path>) -> Self {
        self.own.extend(data.map(as_the_kernel));
        self
    }

    /// Refuses the start of the existing container of the Workspace `name`, whose host binds
    /// `binds` (source, target) it keeps, where one of them is let pass by no rule of clauses 1 to
    /// 4: a container from before them, or made by hand, or one whose older Brood mounted `gh`'s
    /// whole folder, or Claude Code's whole folder without the label `brood.claudeData`. Only a
    /// rebuild applies the rule. `workspace` is the Workspace folder on the host, `claude_data`
    /// the folder of Claude Code's data its label `brood.claudeData` names, and `definition` the
    /// file a rebuild reads (§5, §8).
    pub(crate) fn refuse(
        &self,
        name: &str,
        definition: &Path,
        binds: &[(String, String)],
        workspace: Option<&Path>,
        claude_data: Option<&Path>,
    ) -> Result<(), CoreError> {
        let refused = self.refused(name, binds, workspace, claude_data);
        if refused.is_empty() {
            return Ok(());
        }
        Err(CoreError::Workspace(format!(
            "the container of '{name}' was created with mounts that no Workspace may have now: \
             {}; it starts no more, since only a new container applies the rule: `brood rebuild \
             {name}` makes it anew from {}, where such a mount is refused by name; drop it there, \
             or move its folder out of the home",
            refused.join("; "),
            definition.display()
        )))
    }

    /// Refuses the create of the new container of the Workspace `name` whose binds are `binds`
    /// (source, target), every source of the start among them, where one is let pass by no rule of
    /// clauses 1 to 4; Brood's own pass by clause 4 (SEC-home-via-workspace-and-logins §4, §8).
    pub(crate) fn refuse_new(
        &self,
        name: &str,
        definition: &Path,
        binds: &[(String, String)],
        workspace: Option<&Path>,
        claude_data: Option<&Path>,
    ) -> Result<(), CoreError> {
        let refused = self.refused(name, binds, workspace, claude_data);
        if refused.is_empty() {
            return Ok(());
        }
        Err(CoreError::Workspace(format!(
            "{}: the new container of '{name}' would bind {}, which no Workspace may reach; no \
             choice of logins or --allow-host-path lifts that; drop the mount, or move its folder \
             out of the home",
            definition.display(),
            refused.join("; ")
        )))
    }

    /// Each of `binds` that no rule of clauses 1 to 4 lets pass, with why, as a sentence.
    fn refused(
        &self,
        name: &str,
        binds: &[(String, String)],
        workspace: Option<&Path>,
        claude_data: Option<&Path>,
    ) -> Vec<String> {
        // The folder of this Workspace's own, where it was when the container was created: the
        // setting may have moved since (OPS-claude-data-kept-per-workspace §2).
        // Its record lies beside it, so that no label names a folder of another kind.
        let own_data = claude_data
            .filter(|d| d.file_name().and_then(|n| n.to_str()) == Some(name))
            .filter(|d| {
                d.parent()
                    .is_some_and(|p| p.join(format!("{name}.brood-source")).is_file())
            })
            .map(as_the_kernel);
        // The display's cookie of this Workspace alone: the state folder holds the others' (§4).
        let cookie = self
            .state
            .as_ref()
            .map(|state| as_the_kernel(&crate::display::cookie_file(state, name)));
        // A container with the login binds the places of its own folder; one without it binds
        // nothing of its folder, and keeps its data in a volume (OPS-claude-data-kept-per-workspace
        // §8).
        let with_login = binds.iter().any(|(source, _)| {
            own_data.is_some() && by_its_text(Path::new(source)).parent() == own_data.as_deref()
        });
        let brood_own = |source: &Path, target: &str| {
            // A source whose text names Brood's own mount and the kernel another folder is none.
            if as_the_kernel(source) != by_its_text(source) {
                return false;
            }
            let source = by_its_text(source);
            let profile = target == crate::git_config::PROFILE_TARGET
                && source.parent() == self.git.as_deref()
                && source
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| crate::git_config::check_name(n).is_ok());
            // An entry at the top of the host's Claude Code folder, and a place of this
            // Workspace's own folder of its data (OPS-claude-data-kept-per-workspace §5, §6).
            // Only a container of the layout has them, each at its own name over the base, but the
            // places and the shared entries; `plugins/` only at the seed's place.
            let parent = source.parent();
            let place = source.file_name().and_then(|n| n.to_str());
            let claude = own_data.is_some()
                && parent.is_some()
                && parent == self.claude.as_deref()
                && place.is_some_and(|entry| match entry {
                    "plugins" => target == crate::claude_data::SEED_TARGET,
                    entry => {
                        !crate::claude_data::PLACES.contains(&entry)
                            && !crate::claude_data::is_shared(entry)
                            && target.ends_with(&format!("/{entry}"))
                    }
                });
            let data = parent.is_some()
                && parent == own_data.as_deref()
                && place.is_some_and(|p| crate::claude_data::PLACES.contains(&p));
            // Never for a container without the login, which binds nothing of the host's folder.
            let base = with_login && Some(&source) == self.claude.as_ref();
            self.brood_mounts.contains(&source)
                || base
                || cookie.as_ref() == Some(&source)
                || profile
                || claude
                || data
        };
        let workspace = workspace.map(as_the_kernel);
        binds
            .iter()
            .filter(|(source, target)| !brood_own(Path::new(source), target))
            .filter_map(|(source, target)| {
                let mount = Mount {
                    kind: brood_devcontainer::MountKind::Bind,
                    source: Some(source.clone()),
                    target: target.clone(),
                    read_only: false,
                    subpath: None,
                    tmpfs: Default::default(),
                };
                let why = refused(
                    &mount,
                    self.home.as_deref(),
                    workspace.as_deref(),
                    &self.own,
                )?;
                Some(format!("{source} → {target} {why}"))
            })
            .collect()
    }
}

/// Why `mount` may not reach the host, or `None` where it may: it is no mount from the host, or
/// it lies in the Workspace folder, or apart from the home and Brood's own folders. Its source is
/// judged by its text and as the kernel resolves it, since an engine may bind either (§2).
fn refused(
    mount: &Mount,
    home: Option<&Path>,
    workspace: Option<&Path>,
    own: &[PathBuf],
) -> Option<String> {
    let source = crate::host_path(mount)?;
    if !source.is_absolute() {
        return Some("names no absolute host path, so brood cannot tell where it lies".into());
    }
    let Some(home) = home else {
        return Some(
            "binds a host path, and HOME is not set to an absolute path, so brood cannot keep the \
             home out"
                .into(),
        );
    };
    let home = as_the_kernel(home);
    let judged = |source: PathBuf| {
        if workspace.is_some_and(|w| source.starts_with(w)) {
            return None;
        }
        if source.starts_with(&home) {
            return Some(format!("lies in the home ({})", home.display()));
        }
        if home.starts_with(&source) {
            return Some(format!("holds the home ({})", home.display()));
        }
        own.iter()
            .find(|o| overlap(&source, o))
            .map(|o| format!("meets brood's own folder or a login's ({})", o.display()))
    };
    judged(by_its_text(source)).or_else(|| judged(as_the_kernel(source)))
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-home-via-workspace-and-logins
    use super::*;
    use brood_devcontainer::MountKind;

    fn bind(source: &str, target: &str) -> Mount {
        Mount {
            kind: MountKind::Bind,
            source: Some(source.into()),
            target: target.into(),
            read_only: false,
            subpath: None,
            tmpfs: Default::default(),
        }
    }

    /// A Definition of the Workspace folder `workspace` with `mounts`.
    fn definition(workspace: &Path, mounts: Vec<Mount>) -> Definition {
        let file = workspace.join(".devcontainer.json");
        let text = r#"{ "image": "debian" }"#;
        let mut definition =
            brood_devcontainer::resolve(workspace, &file, text, &|_| None).unwrap();
        definition.mounts = mounts;
        definition
    }

    /// A scratch folder, removed with its guard.
    struct Root(PathBuf);

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A home and a project folder apart from it, both under a scratch folder of `case`.
    fn scratch(case: &str) -> (PathBuf, PathBuf, Root) {
        let root = std::env::temp_dir().join(format!("brood-home-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (home, project) = (root.join("home/me"), root.join("src/alpha"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        (as_the_kernel(&home), as_the_kernel(&project), Root(root))
    }

    fn env_of(home: &Path) -> impl Fn(&str) -> Option<String> {
        let home = home.display().to_string();
        move |name: &str| (name == "HOME").then(|| home.clone())
    }

    // Verifies: SEC-git-config-in-a-volume
    #[test]
    fn a_git_profiles_folder_passes_as_broods_own_only_where_bound_at_its_target() {
        let (home, project, _root) = scratch("git-profile");
        let env = env_of(&home);
        let git = home.join(".config/brood/git");
        for folder in ["host", "work", "work/sub", "Work"] {
            std::fs::create_dir_all(git.join(folder)).unwrap();
        }
        let held = Held::of(&env);
        let file = project.join(".devcontainer.json");
        let refuse = |source: &Path, target: &str| {
            let binds = [(source.display().to_string(), target.to_string())];
            held.refuse("alpha", &file, &binds, Some(&project), None)
        };
        let profile = crate::git_config::PROFILE_TARGET;
        refuse(&git.join("work"), profile).unwrap();
        refuse(&git.join("host"), crate::git_config::HOST_TARGET).unwrap();
        for (source, target) in [
            (git.join("work"), "/elsewhere"),
            (git.join("work/sub"), profile),
            (git.join("Work"), profile),
            (git.clone(), profile),
        ] {
            let error = refuse(&source, target).unwrap_err().to_string();
            assert!(error.contains(&source.display().to_string()), "{error}");
        }
    }

    #[test]
    fn a_mount_in_the_home_or_holding_it_is_refused_with_its_reason() {
        let (home, project, _root) = scratch("in-home");
        let env = env_of(&home);
        let root = home.parent().unwrap().parent().unwrap().to_path_buf();
        let cases = [
            (home.clone(), "lies in the home"),
            (home.join("bin"), "lies in the home"),
            (home.join(".local"), "lies in the home"),
            (home.join(".ssh"), "lies in the home"),
            (home.join(".m2"), "lies in the home"),
            (home.join(".gitconfig"), "lies in the home"),
            (home.join(".config/git"), "lies in the home"),
            (home.parent().unwrap().to_path_buf(), "holds the home"),
            (root, "holds the home"),
            (PathBuf::from("/"), "holds the home"),
        ];
        for (source, why) in cases {
            for read_only in [false, true] {
                let mut mount = bind(&source.display().to_string(), "/m");
                mount.read_only = read_only;
                let error = refuse(
                    &definition(&project, vec![mount]),
                    &env,
                    Some(&project),
                    None,
                )
                .unwrap_err()
                .to_string();
                assert!(error.contains(why), "{}: {error}", source.display());
                assert!(error.contains(" → /m "), "{error}");
                assert!(error.contains(".devcontainer.json"), "{error}");
                assert!(error.contains("move its folder out of the home"), "{error}");
            }
        }
    }

    #[test]
    fn the_workspace_mount_and_a_volume_of_an_absolute_path_are_judged_too() {
        let (home, project, _root) = scratch("ws-mount");
        let env = env_of(&home);
        let mut definition = definition(&project, Vec::new());
        definition.workspace_mount = bind(&home.join("code").display().to_string(), "/w");
        let error = refuse(&definition, &env, Some(&project), None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        // A login's folder as the Workspace's own is never left out by the logins.
        for login in [".claude", ".config/gh"] {
            let mut definition = self::definition(&project, Vec::new());
            definition.workspace_mount = bind(&home.join(login).display().to_string(), "/w");
            let error = refuse(&definition, &env, Some(&project), None)
                .unwrap_err()
                .to_string();
            assert!(error.contains("lies in the home"), "{login}: {error}");
        }
        let mut definition = self::definition(&project, Vec::new());
        let mut volume = bind(&home.join(".ssh").display().to_string(), "/s");
        volume.kind = MountKind::Volume;
        definition.mounts.push(volume);
        let error = refuse(&definition, &env, Some(&project), None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        // A named volume is no mount from the host.
        let mut definition = self::definition(&project, Vec::new());
        let mut named = bind("cache", "/c");
        named.kind = MountKind::Volume;
        definition.mounts.push(named);
        refuse(&definition, &env, Some(&project), None).unwrap();
    }

    #[test]
    fn dots_and_links_are_resolved_before_the_comparison() {
        let (home, project, _root) = scratch("links");
        let env = env_of(&home);
        std::fs::write(home.join(".gitconfig"), "").unwrap();
        std::os::unix::fs::symlink(home.join(".gitconfig"), project.join("x")).unwrap();
        let through_link = bind(&project.join("x").display().to_string(), "/x");
        let error = refuse(
            &definition(&project, vec![through_link]),
            &env,
            Some(&project),
            None,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        let dots = format!("{}/../../home/me/.ssh", project.display());
        let error = refuse(
            &definition(&project, vec![bind(&dots, "/s")]),
            &env,
            Some(&project),
            None,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("lies in the home"), "{error}");
    }

    #[test]
    fn dots_after_a_link_are_judged_where_the_kernel_resolves_them() {
        // The text `<project>/l/..` names the project; the kernel follows `l` first and names the
        // folder that holds the link's target, in the home.
        let (home, project, _root) = scratch("dots-link");
        let env = env_of(&home);
        std::fs::create_dir_all(home.join("secret/inner")).unwrap();
        std::os::unix::fs::symlink(home.join("secret/inner"), project.join("l")).unwrap();
        let dots = format!("{}/l/..", project.display());
        let error = refuse(
            &definition(&project, vec![bind(&dots, "/probe")]),
            &env,
            Some(&project),
            None,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        // The text of a login's folder, which the logins leave out, binds the home the same way.
        let claude = home.join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        std::os::unix::fs::symlink(home.join("secret/inner"), claude.join("l")).unwrap();
        let login = format!("{}/l/..", claude.display());
        let error = refuse(
            &definition(&project, vec![bind(&login, "/probe")]),
            &env,
            Some(&project),
            None,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        // A container that binds it starts no more (§5).
        let binds = [(dots, "/probe".to_string())];
        let error = Held::of(&env)
            .refuse(
                "alpha",
                &project.join(".devcontainer.json"),
                &binds,
                Some(&project),
                None,
            )
            .unwrap_err()
            .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        // Nor does one whose text names Brood's own mount of `gh`'s `hosts.yml` (§4).
        let gh = home.join(".config/gh");
        std::fs::create_dir_all(&gh).unwrap();
        std::os::unix::fs::symlink(home.join("secret/inner"), gh.join("l")).unwrap();
        let hosts = format!("{}/l/../hosts.yml", gh.display());
        let binds = [(hosts, "/home/me/.config/gh/hosts.yml".to_string())];
        let error = Held::of(&env)
            .refuse(
                "alpha",
                &project.join(".devcontainer.json"),
                &binds,
                Some(&project),
                None,
            )
            .unwrap_err()
            .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        // Dots after a link out of the home are refused by their text, which Docker and
        // Podman bind, though the kernel names a folder outside the home.
        let away = project.parent().unwrap().join("away/inner");
        std::fs::create_dir_all(&away).unwrap();
        std::fs::create_dir_all(home.join("x")).unwrap();
        std::os::unix::fs::symlink(&away, home.join("x/l")).unwrap();
        let out = format!("{}/l/..", home.join("x").display());
        let error = refuse(
            &definition(&project, vec![bind(&out, "/probe")]),
            &env,
            Some(&project),
            None,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        // A part that does not exist, and a `..` after it, leave the link after them to the kernel.
        let missing = format!("{}/missing/../l/..", project.display());
        let error = refuse(
            &definition(&project, vec![bind(&missing, "/probe")]),
            &env,
            Some(&project),
            None,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("lies in the home"), "{error}");
        // Dots after a link that stay in the project pass, as the kernel resolves them too.
        std::fs::create_dir_all(project.join("sub/deeper")).unwrap();
        std::os::unix::fs::symlink(project.join("sub/deeper"), project.join("m")).unwrap();
        let inside = format!("{}/m/..", project.display());
        refuse(
            &definition(&project, vec![bind(&inside, "/probe")]),
            &env,
            Some(&project),
            None,
        )
        .unwrap();
    }

    #[test]
    fn a_relative_source_and_a_missing_home_are_refused() {
        let (home, project, _root) = scratch("relative");
        let relative = refuse(
            &definition(&project, vec![bind("relative/x", "/x")]),
            &env_of(&home),
            Some(&project),
            None,
        )
        .unwrap_err()
        .to_string();
        assert!(
            relative.contains("names no absolute host path"),
            "{relative}"
        );
        // A HOME that names no absolute path tells no home either.
        for empty in [None, Some(String::new()), Some("relative".to_string())] {
            let env = move |name: &str| (name == "HOME").then(|| empty.clone()).flatten();
            let error = refuse(
                &definition(&project, Vec::new()),
                &env,
                Some(&project),
                None,
            )
            .unwrap_err()
            .to_string();
            assert!(error.contains("HOME is not set"), "{error}");
        }
    }

    #[test]
    fn the_workspace_folder_and_a_mount_in_it_pass() {
        let (home, project, _root) = scratch("passes");
        let env = env_of(&home);
        let inside = bind(&project.join("data").display().to_string(), "/d");
        let elsewhere = bind("/srv/shared", "/srv");
        refuse(
            &definition(&project, vec![inside, elsewhere]),
            &env,
            Some(&project),
            None,
        )
        .unwrap();
        // A project in the home passes, and so do the mounts in it.
        let in_home = home.join("code/beta");
        std::fs::create_dir_all(&in_home).unwrap();
        let inside = bind(&in_home.join("x").display().to_string(), "/x");
        refuse(
            &definition(&in_home, vec![inside]),
            &env,
            Some(&in_home),
            None,
        )
        .unwrap();
    }

    #[test]
    fn a_workspace_folder_that_holds_the_home_or_meets_broods_folders_is_refused() {
        let (home, _, _root) = scratch("ws-folder");
        let env = env_of(&home);
        let cases = [
            (home.clone(), "is the home"),
            (home.parent().unwrap().to_path_buf(), "is the home"),
            (home.join(".config"), "meets brood's own folder"),
            (home.join(".config/brood/x"), "meets brood's own folder"),
            (home.join(".cache/brood"), "meets brood's own folder"),
            (home.join(".local/share"), "meets brood's own folder"),
            (home.join(".local/state/brood"), "meets brood's own folder"),
            (
                home.join(".claude"),
                "meets brood's own folder or a login's",
            ),
            (
                home.join(".claude/projects"),
                "meets brood's own folder or a login's",
            ),
            (
                home.join(".config/gh"),
                "meets brood's own folder or a login's",
            ),
        ];
        for (folder, why) in cases {
            std::fs::create_dir_all(&folder).unwrap();
            let error = refuse(&definition(&folder, Vec::new()), &env, Some(&folder), None)
                .unwrap_err()
                .to_string();
            assert!(error.contains(why), "{}: {error}", folder.display());
            assert!(error.contains("the Workspace folder"), "{error}");
        }
    }

    // Verifies: OPS-programs-current-from-host-copies SEC-logins-host-or-none-chosen
    #[test]
    fn broods_own_folders_outside_the_home_are_refused_as_mounts() {
        // Out of the home, this rule alone keeps a Definition from Brood's settings and the
        // profiles of an older Brood, the copies of Claude Code and `gh` other Workspaces are
        // installed from (OPS-programs-current-from-host-copies §6), and each login's folder
        // (SEC-home-via-workspace-and-logins §4), whatever the logins.
        let (home, project, _root) = scratch("own-outside");
        let root = home.parent().unwrap().parent().unwrap().to_path_buf();
        let (config, state) = (root.join("xdg-config"), root.join("xdg-state"));
        let cache = root.join("xdg-cache");
        let (claude, gh) = (root.join("claude-config"), root.join("gh-config"));
        let vars = [
            ("HOME", home.clone()),
            ("XDG_CONFIG_HOME", config.clone()),
            ("XDG_STATE_HOME", state.clone()),
            ("XDG_CACHE_HOME", cache.clone()),
            ("CLAUDE_CONFIG_DIR", claude.clone()),
            ("GH_CONFIG_DIR", gh.clone()),
        ];
        let env = move |name: &str| {
            vars.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.display().to_string())
        };
        for source in [
            config.join("brood"),
            config.join("brood/settings.json"),
            config.join("brood/logins/work/gh"),
            config.clone(),
            state.join("brood/display"),
            cache.join("brood/claude/linux-x64"),
            cache.join("brood/gh"),
            cache.clone(),
            claude.join("projects"),
            gh.join("config.yml"),
            root.clone(),
        ] {
            let mount = bind(&source.display().to_string(), "/o");
            let error = refuse(
                &definition(&project, vec![mount]),
                &env,
                Some(&project),
                None,
            )
            .unwrap_err()
            .to_string();
            assert!(
                error.contains("meets brood's own folder") || error.contains("holds the home"),
                "{}: {error}",
                source.display()
            );
        }
        // A folder beside them passes.
        let beside = bind(&root.join("xdg-other").display().to_string(), "/o");
        refuse(
            &definition(&project, vec![beside]),
            &env,
            Some(&project),
            None,
        )
        .unwrap();
    }
}
