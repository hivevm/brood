//! The logins a Workspace gets: the configuration folders of Claude Code and of `gh`, the host's
//! own or a profile's, or none (SEC-logins-chosen-per-workspace). The host's are mounted where the
//! Definition does not mount them itself; a profile's take the place of such a mount.

use std::path::{Component, Path, PathBuf};

use brood_devcontainer::{Definition, Mount, MountKind};

use crate::CoreError;

/// A configuration folder that holds a login.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login {
    Claude,
    Gh,
}

impl Login {
    pub const ALL: [Login; 2] = [Login::Claude, Login::Gh];

    /// The variable that names the folder, on the host and in the container.
    pub fn variable(self) -> &'static str {
        match self {
            Self::Claude => "CLAUDE_CONFIG_DIR",
            Self::Gh => "GH_CONFIG_DIR",
        }
    }

    /// Where the folder lies in a container whose Definition names no place for it (§3).
    pub fn default_target(self) -> &'static str {
        match self {
            Self::Claude => "/brood/claude",
            Self::Gh => "/brood/gh",
        }
    }

    /// The folder a profile keeps it in (§6).
    pub(crate) fn folder_of_profile(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Gh => "gh",
        }
    }

    /// The file in its folder that holds the login where no keyring does, as in a container.
    pub(crate) fn file(self) -> &'static str {
        match self {
            Self::Claude => ".credentials.json",
            Self::Gh => "hosts.yml",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Gh => "gh",
        }
    }

    /// The host's folder: the one its variable names, otherwise `$HOME/.claude` for Claude Code,
    /// and `$XDG_CONFIG_HOME/gh` or `$HOME/.config/gh` for `gh` (§1). `None` where nothing names
    /// one.
    pub fn host_folder(self, env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
        let set = |name: &str| env(name).filter(|v| !v.is_empty());
        if let Some(dir) = set(self.variable()) {
            return Some(PathBuf::from(dir));
        }
        let home = set("HOME").map(PathBuf::from);
        match self {
            Self::Claude => home.map(|h| h.join(".claude")),
            Self::Gh => set("XDG_CONFIG_HOME")
                .map(|c| Path::new(&c).join("gh"))
                .or_else(|| home.map(|h| h.join(".config").join("gh"))),
        }
    }
}

/// What the choice of logins adds to a Workspace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shared {
    /// The mounts added after the Definition's own.
    pub mounts: Vec<Mount>,
    /// The variables added to the container's environment.
    pub env: Vec<(String, String)>,
    /// The host folders the mounts need, which `brood up` creates where they are missing.
    pub folders: Vec<PathBuf>,
    /// The Workspace gets no login (§4).
    pub withheld: bool,
    /// Each mount of the Definition that a profile's folder took the place of, as a sentence (§8).
    pub replaced: Vec<String>,
}

/// `path` without `.` and `..`, its deepest existing ancestor with its symbolic links resolved,
/// and the rest as written: a folder that does not exist yet still compares by where it would lie.
/// Paths compare with `..` removed (SEC-logins-chosen-per-workspace §4): a `..` with no name
/// before it is dropped, where `brood_devcontainer::normal` keeps it, since that one cleans paths
/// that may be relative and must not climb out unseen. For an absolute path the two agree once
/// links are resolved, as `/..` is `/`; only a relative path, a bind source of `share`, differs.
pub(crate) fn resolved(path: &Path) -> PathBuf {
    let mut lexical = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                lexical.pop();
            }
            other => lexical.push(other),
        }
    }
    let mut existing = lexical.as_path();
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = std::fs::canonicalize(existing) {
            return rest.iter().rev().fold(real, |path, part| path.join(part));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                existing = parent;
            }
            _ => return lexical,
        }
    }
}

/// The mounts and variables that give the Workspace of `definition` the host's logins found
/// through `env` (§3). A Definition that mounts a host folder itself keeps its mount, and
/// gets none added for it. Refuses, before any call to the engine, what would leave a Workspace
/// without a login (§1, §3).
pub fn share(
    definition: &Definition,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Shared, CoreError> {
    let folder = |login: Login| match login.host_folder(env) {
        Some(host) if host.is_absolute() => Ok(host),
        Some(host) => Err(CoreError::Workspace(format!(
            "the host's {} folder '{}' is no absolute path; set {} to one",
            login.name(),
            host.display(),
            login.variable()
        ))),
        None => Err(CoreError::Workspace(format!(
            "brood finds no folder of the host's {} login: neither {} nor HOME is set",
            login.name(),
            login.variable()
        ))),
    };
    give(definition, &folder)
}

/// Gives the Workspace of `definition` the logins of the profile `name`. Its folders take the place
/// of each mount of the host's own, in `definition` itself; what remains of it may reach no login
/// (§8).
pub fn give_profile(
    definition: &mut Definition,
    name: &str,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Shared, CoreError> {
    let profile = crate::profiles::folder(env, name)?;
    let mut remains = definition.clone();
    remains.mounts.clear();
    let mut replaced = Vec::new();
    for mount in &mut definition.mounts {
        let source = crate::host_path(mount).map(resolved);
        let login = Login::ALL.into_iter().find(|login| {
            let hosts = candidate_folders(*login, env);
            source.is_some() && hosts.iter().any(|h| Some(resolved(h)) == source)
        });
        let Some(login) = login else {
            remains.mounts.push(mount.clone());
            continue;
        };
        let folder = profile.join(login.folder_of_profile());
        replaced.push(format!(
            "the mount {} → {} of the definition: the Workspace gets the {} login of the profile \
             '{name}' there",
            mount.source.as_deref().unwrap_or_default(),
            mount.target,
            login.name()
        ));
        *mount = login_mount(&folder, mount.target.clone());
    }
    withhold(&remains, env)?;
    let folder = |login: Login| Ok(profile.join(login.folder_of_profile()));
    Ok(Shared {
        replaced,
        ..give(definition, &folder)?
    })
}

/// A writable bind of the login folder `source` at `target`.
fn login_mount(source: &Path, target: String) -> Mount {
    Mount {
        kind: MountKind::Bind,
        source: Some(source.display().to_string()),
        target,
        read_only: false,
        subpath: None,
        tmpfs: Default::default(),
    }
}

/// The mounts and variables that give the Workspace of `definition` the login folders `folder`
/// names, each where the Definition does not mount it already (§3).
fn give(
    definition: &Definition,
    folder: &dyn Fn(Login) -> Result<PathBuf, CoreError>,
) -> Result<Shared, CoreError> {
    let refuse =
        |why: String| CoreError::Workspace(format!("{}: {why}", definition.file.display()));
    let own: Vec<&Mount> = std::iter::once(&definition.workspace_mount)
        .chain(&definition.mounts)
        .collect();
    let mut shared = Shared::default();
    for login in Login::ALL {
        if definition.remote_env.contains_key(login.variable()) {
            return Err(refuse(format!(
                "remoteEnv: {} would hide the {} login this Workspace gets; \
                 set it in containerEnv instead",
                login.variable(),
                login.name()
            )));
        }
        let host = folder(login)?;
        // Made where it is missing, whoever mounts it: the engine binds no missing source.
        shared.folders.push(host.clone());
        let wanted = resolved(&host);
        // A mount from the host is a bind, or a volume whose source is an absolute path, by the
        // one rule of `host_path` (§4), as `withhold` reads it.
        let mounted = own
            .iter()
            .any(|m| crate::host_path(m).is_some_and(|s| resolved(s) == wanted));
        if mounted {
            continue;
        }
        let target = match definition.container_env.get(login.variable()) {
            Some(target) if !target.is_empty() => target.clone(),
            _ => {
                shared.env.push((
                    login.variable().to_string(),
                    login.default_target().to_string(),
                ));
                login.default_target().to_string()
            }
        };
        if let Some(other) = own
            .iter()
            .find(|m| crate::mount_target(&m.target) == crate::mount_target(&target))
        {
            return Err(refuse(format!(
                "the mount {} → {} takes the place where this Workspace gets the {} login ({}); \
                 drop that mount, or point {} in containerEnv elsewhere",
                other.source.as_deref().unwrap_or("(none)"),
                other.target,
                login.name(),
                host.display(),
                login.variable()
            )));
        }
        if let Some(added) = shared.mounts.iter().find(|m| {
            let (a, b) = (crate::mount_target(&m.target), crate::mount_target(&target));
            a.starts_with(&b) || b.starts_with(&a)
        }) {
            return Err(refuse(format!(
                "containerEnv puts the logins of Claude Code and gh at {} and {}, which overlap; \
                 give each a folder of its own",
                added.target, target
            )));
        }
        shared.mounts.push(login_mount(&host, target));
    }
    Ok(shared)
}

/// The variables in which `gh` and Claude Code take a login, which a Definition whose logins are
/// withheld may not read from the host by `${localEnv:...}`
/// (SEC-logins-chosen-per-workspace §4).
pub const LOGIN_VARIABLES: &[&str] = &[
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "CLAUDE_CODE_OAUTH_TOKEN",
];

/// Every folder of the host that may hold `login`: the one its variable names, and the default
/// beside it, since a login may lie in either (§1).
fn candidate_folders(login: Login, env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let set = |name: &str| env(name).filter(|v| !v.is_empty());
    let mut folders = Vec::new();
    if let Some(dir) = set(login.variable()) {
        folders.push(PathBuf::from(dir));
    }
    let home = set("HOME").map(PathBuf::from);
    match login {
        Login::Claude => folders.extend(home.map(|h| h.join(".claude"))),
        Login::Gh => {
            folders.extend(set("XDG_CONFIG_HOME").map(|c| Path::new(&c).join("gh")));
            folders.extend(home.map(|h| h.join(".config").join("gh")));
        }
    }
    folders.retain(|f| f.is_absolute());
    folders
}

/// What a Workspace of `definition` gets where its logins are withheld: nothing. Refuses, before
/// any call to the engine, a mount of the Definition's own from the host whose source is a login
/// folder, lies in one, or holds one, as `$HOME` does; and one whose source is no absolute path, or
/// any such mount where no login folder can be told (SEC-logins-chosen-per-workspace §4). The
/// folder of Brood's settings and profiles counts too.
pub fn withhold(
    definition: &Definition,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Shared, CoreError> {
    let refuse = |mount: &Mount, why: String| {
        CoreError::Workspace(format!(
            "{}: the mount {} → {} {why}, which this Workspace does not get; --logins (logins in \
             the API) names the logins it gets: a profile's, or with `--logins host` the host's \
             own; read the definition first",
            definition.file.display(),
            mount.source.as_deref().unwrap_or_default(),
            mount.target,
        ))
    };
    let own = std::iter::once(&definition.workspace_mount).chain(&definition.mounts);
    for mount in own {
        // A mount from the host is a bind, or a volume whose source is an absolute path, by the
        // one rule of `host_path` (§4).
        let Some(source) = crate::host_path(mount) else {
            continue;
        };
        if !source.is_absolute() {
            return Err(refuse(
                mount,
                "names no absolute host path, so brood cannot tell whether it reaches a login"
                    .into(),
            ));
        }
        let source = resolved(source);
        for login in Login::ALL {
            let folders = candidate_folders(login, env);
            if folders.is_empty() {
                return Err(refuse(
                    mount,
                    format!(
                        "binds a host path, and brood finds no folder of the host's {} login to \
                         keep out: neither {} nor HOME is set",
                        login.name(),
                        login.variable()
                    ),
                ));
            }
            for host in folders.iter().map(|f| resolved(f)) {
                if source.starts_with(&host) || host.starts_with(&source) {
                    return Err(refuse(
                        mount,
                        format!(
                            "reaches the host's {} login ({})",
                            login.name(),
                            host.display()
                        ),
                    ));
                }
            }
        }
        if let Some(folder) = crate::settings::folder(env).map(|f| resolved(&f))
            && (source.starts_with(&folder) || folder.starts_with(&source))
        {
            return Err(refuse(
                mount,
                format!(
                    "reaches brood's settings and login profiles ({})",
                    folder.display()
                ),
            ));
        }
    }
    Ok(Shared {
        withheld: true,
        ..Shared::default()
    })
}

/// Refuses, whatever the choice of logins, a mount of `definition` that reaches the host's copy of
/// Claude Code, from which every other Workspace is installed (OPS-claude-kept-on-host §5). One
/// that holds the whole home passes here: with the host's logins a Workspace may bind it, and
/// `withhold` refuses it otherwise.
pub fn refuse_copy(
    definition: &Definition,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(), CoreError> {
    let Some(copy) = crate::claude_copy::folder(env).map(|f| resolved(&f)) else {
        return Ok(());
    };
    let home = env("HOME").filter(|h| !h.is_empty());
    let home = home.map(|h| resolved(Path::new(&h)));
    for mount in std::iter::once(&definition.workspace_mount).chain(&definition.mounts) {
        let Some(source) = crate::host_path(mount).map(resolved) else {
            continue;
        };
        let holds_home = home.as_ref().is_some_and(|h| h.starts_with(&source));
        if source.starts_with(&copy) || (copy.starts_with(&source) && !holds_home) {
            return Err(CoreError::Workspace(format!(
                "{}: the mount {} → {} reaches brood's copy of Claude Code ({}), from which other \
                 Workspaces are installed; no Workspace may reach it, so drop that mount",
                definition.file.display(),
                mount.source.as_deref().unwrap_or_default(),
                mount.target,
                copy.display()
            )));
        }
    }
    Ok(())
}

/// Creates each missing folder with the mode `0700`, since the engine binds no missing source
/// (§3). A folder that exists keeps its mode; missing parents get the usual one.
pub fn create_missing(folders: &[PathBuf]) -> Result<(), CoreError> {
    use std::os::unix::fs::DirBuilderExt;
    for folder in folders.iter().filter(|f| !f.exists()) {
        if let Some(parent) = folder.parent() {
            std::fs::create_dir_all(parent).map_err(CoreError::Io)?;
        }
        match std::fs::DirBuilder::new().mode(0o700).create(folder) {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                return Err(CoreError::Io(e));
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-logins-chosen-per-workspace OPS-claude-kept-on-host
    use super::*;
    use std::collections::{BTreeMap, HashMap};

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

    fn definition(mounts: Vec<Mount>, env: &[(&str, &str)]) -> Definition {
        Definition {
            file: PathBuf::from("/src/alpha/.devcontainer/devcontainer.json"),
            name: None,
            image: "debian".into(),
            build: None,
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
            run_args: Default::default(),
            features: Vec::new(),
            override_order: Vec::new(),
            lock: None,
            lifecycle: Default::default(),
            forward_ports: Vec::new(),
            ports_attributes: Default::default(),
            host_requirements: Default::default(),
            app_ports: Vec::new(),
            brood: Default::default(),
            not_acted_on: Vec::new(),
        }
    }

    fn host(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name| vars.get(name).cloned()
    }

    const HOME: &[(&str, &str)] = &[("HOME", "/nonexistent/home/u")];

    fn shown(mounts: &[Mount]) -> Vec<(&str, &str)> {
        mounts
            .iter()
            .map(|m| (m.source.as_deref().unwrap_or(""), m.target.as_str()))
            .collect()
    }

    #[test]
    fn the_host_folders_are_found_as_claude_code_and_gh_find_them() {
        let env = host(HOME);
        assert_eq!(
            Login::Claude.host_folder(&env),
            Some(PathBuf::from("/nonexistent/home/u/.claude"))
        );
        assert_eq!(
            Login::Gh.host_folder(&env),
            Some(PathBuf::from("/nonexistent/home/u/.config/gh"))
        );
        let vars = [
            ("HOME", "/h"),
            ("CLAUDE_CONFIG_DIR", "/cc"),
            ("XDG_CONFIG_HOME", "/xdg"),
        ];
        let env = host(&vars);
        assert_eq!(Login::Claude.host_folder(&env), Some(PathBuf::from("/cc")));
        assert_eq!(Login::Gh.host_folder(&env), Some(PathBuf::from("/xdg/gh")));
        let vars = [("HOME", "/h"), ("GH_CONFIG_DIR", "/g")];
        assert_eq!(
            Login::Gh.host_folder(&host(&vars)),
            Some(PathBuf::from("/g"))
        );
        assert_eq!(Login::Gh.host_folder(&host(&[])), None);
    }

    #[test]
    fn a_definition_without_the_mounts_gets_both_at_brood_s_places() {
        let shared = share(&definition(vec![], &[]), &host(HOME)).unwrap();
        assert_eq!(
            shown(&shared.mounts),
            [
                ("/nonexistent/home/u/.claude", "/brood/claude"),
                ("/nonexistent/home/u/.config/gh", "/brood/gh"),
            ]
        );
        assert!(shared.mounts.iter().all(|m| !m.read_only));
        assert_eq!(
            shared.env,
            [
                ("CLAUDE_CONFIG_DIR".to_string(), "/brood/claude".to_string()),
                ("GH_CONFIG_DIR".to_string(), "/brood/gh".to_string()),
            ]
        );
        assert_eq!(shared.folders.len(), 2);
    }

    #[test]
    fn a_definition_that_mounts_a_login_keeps_its_mount_and_names_the_place_of_the_other() {
        let d = definition(
            vec![bind("/nonexistent/home/u/.claude", "/home/vscode/.claude")],
            &[
                ("CLAUDE_CONFIG_DIR", "/home/vscode/.claude"),
                ("GH_CONFIG_DIR", "/home/vscode/.config/gh"),
            ],
        );
        let shared = share(&d, &host(HOME)).unwrap();
        assert_eq!(
            shown(&shared.mounts),
            [("/nonexistent/home/u/.config/gh", "/home/vscode/.config/gh")]
        );
        assert!(shared.env.is_empty());
        // Both folders are made where missing, the one the definition mounts included.
        assert_eq!(
            shared.folders,
            [
                PathBuf::from("/nonexistent/home/u/.claude"),
                PathBuf::from("/nonexistent/home/u/.config/gh")
            ]
        );
    }

    #[test]
    fn a_login_mounted_by_a_volume_named_by_its_absolute_path_gets_no_second_mount() {
        let volume = Mount {
            kind: MountKind::Volume,
            ..bind("/nonexistent/home/u/.claude", "/home/vscode/.claude")
        };
        let shared = share(&definition(vec![volume], &[]), &host(HOME)).unwrap();
        assert_eq!(
            shown(&shared.mounts),
            [("/nonexistent/home/u/.config/gh", "/brood/gh")]
        );
        assert_eq!(
            shared.env,
            [("GH_CONFIG_DIR".to_string(), "/brood/gh".to_string())]
        );
    }

    #[test]
    fn what_would_leave_a_workspace_without_a_login_is_refused() {
        let mut d = definition(vec![], &[]);
        d.remote_env.insert(
            "CLAUDE_CONFIG_DIR".into(),
            Some("/home/node/.claude".into()),
        );
        let error = share(&d, &host(HOME)).unwrap_err().to_string();
        assert!(error.contains("remoteEnv: CLAUDE_CONFIG_DIR"), "{error}");

        let d = definition(
            vec![],
            &[("CLAUDE_CONFIG_DIR", "/cfg"), ("GH_CONFIG_DIR", "/cfg/gh")],
        );
        let error = share(&d, &host(HOME)).unwrap_err().to_string();
        assert!(error.contains("which overlap"), "{error}");

        let plain = definition(vec![], &[]);
        let error = share(&plain, &host(&[])).unwrap_err().to_string();
        assert!(
            error.contains("neither CLAUDE_CONFIG_DIR nor HOME"),
            "{error}"
        );
        let relative = [("HOME", "/h"), ("GH_CONFIG_DIR", "gh")];
        let error = share(&plain, &host(&relative)).unwrap_err().to_string();
        assert!(error.contains("no absolute path"), "{error}");
    }

    #[test]
    fn another_source_where_a_login_must_go_is_refused() {
        let d = definition(
            vec![bind("/data/cfg", "/cfg/")],
            &[("CLAUDE_CONFIG_DIR", "/cfg")],
        );
        let error = share(&d, &host(HOME)).unwrap_err().to_string();
        assert!(
            error.contains("the mount /data/cfg → /cfg/ takes the place"),
            "{error}"
        );
        assert!(error.contains("Claude Code login"), "{error}");
        let d = definition(vec![bind("/data/gh", "/brood/gh")], &[]);
        let error = share(&d, &host(HOME)).unwrap_err().to_string();
        assert!(error.contains("gh login"), "{error}");
    }

    #[test]
    fn a_link_to_a_host_folder_counts_as_the_folder() {
        let root = std::env::temp_dir().join(format!("brood-login-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("home/.claude")).unwrap();
        std::os::unix::fs::symlink(root.join("home/.claude"), root.join("link")).unwrap();
        let d = definition(vec![bind(root.join("link").to_str().unwrap(), "/c")], &[]);
        let home = root.join("home").display().to_string();
        let vars = [("HOME", home.as_str())];
        let shared = share(&d, &host(&vars)).unwrap();
        assert!(
            shared.mounts.iter().all(|m| m.target != "/brood/claude"),
            "{:?}",
            shared.mounts
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The environment of a home of the test's own, with the profile `work`, and its folder.
    fn with_profile(case: &str) -> (PathBuf, impl Fn(&str) -> Option<String> + use<>, PathBuf) {
        let home = std::env::temp_dir().join(format!("brood-give-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let env = host(&[("HOME", home.to_str().unwrap())]);
        crate::profiles::make(&env, "work").unwrap();
        let work = home.join(".config/brood/logins/work");
        (home, env, work)
    }

    #[test]
    fn a_profile_takes_the_place_of_each_mount_of_the_hosts_logins() {
        let (home, env, work) = with_profile("replace");
        let path = |p: PathBuf| p.display().to_string();
        let mut d = definition(
            vec![
                bind("/data", "/data"),
                Mount {
                    kind: MountKind::Volume,
                    read_only: true,
                    ..bind(&path(home.join(".claude")), "/home/vscode/.claude")
                },
                bind(
                    &path(home.join(".config/x/../gh")),
                    "/home/vscode/.config/gh",
                ),
            ],
            &[],
        );
        let shared = give_profile(&mut d, "work", &env).unwrap();
        assert_eq!(shared.mounts, []);
        assert_eq!(shared.env, []);
        assert_eq!(shared.replaced.len(), 2, "{:?}", shared.replaced);
        assert_eq!(
            d.mounts,
            [
                bind("/data", "/data"),
                bind(&path(work.join("claude")), "/home/vscode/.claude"),
                bind(&path(work.join("gh")), "/home/vscode/.config/gh"),
            ]
        );
        // Without such a mount, they lie where the host's would.
        let mut plain = definition(vec![], &[]);
        let shared = give_profile(&mut plain, "work", &env).unwrap();
        assert_eq!(
            shown(&shared.mounts),
            [
                (path(work.join("claude")).as_str(), "/brood/claude"),
                (path(work.join("gh")).as_str(), "/brood/gh"),
            ]
        );
        assert!(shared.replaced.is_empty() && !shared.withheld);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_hosts_copy_of_claude_code_is_mounted_by_no_definition() {
        let env = host(HOME);
        for (source, refused) in [
            ("/nonexistent/home/u/.cache", true),
            ("/nonexistent/home/u/.cache/brood", true),
            ("/nonexistent/home/u/.cache/brood/claude/linux-x64", true),
            ("/nonexistent/home/u/x/../.cache/", true),
            ("/nonexistent/home/u/.cache/pip", false),
            // The home as a whole: the choice of logins decides.
            ("/nonexistent/home/u", false),
            ("/", false),
        ] {
            let d = definition(vec![bind(source, "/x")], &[]);
            match refuse_copy(&d, &env) {
                Ok(()) => assert!(!refused, "{source}"),
                Err(e) => {
                    let e = e.to_string();
                    assert!(
                        refused && e.contains("→ /x") && !e.contains("--logins"),
                        "{e}"
                    );
                }
            }
        }
        let elsewhere = host(&[("HOME", "/h"), ("XDG_CACHE_HOME", "/c")]);
        refuse_copy(&definition(vec![bind("/c", "/x")], &[]), &elsewhere).unwrap_err();
    }

    #[test]
    fn what_remains_beside_a_profile_may_reach_no_login() {
        let (home, env, work) = with_profile("remains");
        for source in [
            home.clone(),
            home.join(".claude/projects"),
            home.join(".config"),
            home.join(".config/brood/settings.json"),
            work.join("claude"),
            work.parent().unwrap().to_path_buf(),
        ] {
            let source = source.display().to_string();
            let mut d = definition(vec![bind(&source, "/x")], &[]);
            let error = give_profile(&mut d, "work", &env).unwrap_err().to_string();
            assert!(
                error.contains("→ /x") && error.contains("--logins"),
                "{error}"
            );
            // Nor may it where the logins are withheld.
            let d = definition(vec![bind(&source, "/x")], &[]);
            withhold(&d, &env).unwrap_err();
        }
        // The folder of the Workspace itself is replaced by nothing.
        let mut d = definition(vec![], &[]);
        d.workspace_mount = bind(home.join(".claude").to_str().unwrap(), "/w");
        give_profile(&mut d, "work", &env).unwrap_err();
        let mut d = definition(vec![], &[]);
        d.remote_env.insert("GH_CONFIG_DIR".into(), None);
        give_profile(&mut d, "work", &env).unwrap_err();
        let error = give_profile(&mut definition(vec![], &[]), "gone", &env);
        let error = error.unwrap_err().to_string();
        assert!(
            error.contains("no login profile is named 'gone'"),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_missing_folder_is_made_for_the_user_alone_and_an_existing_one_keeps_its_mode() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("brood-login-mode-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let missing = root.join("home/.config/gh");
        let parent = root.join("home/.config");
        let existing = root.join("home/.claude");
        std::fs::create_dir_all(&existing).unwrap();
        std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o755)).unwrap();
        create_missing(&[missing.clone(), existing.clone()]).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&missing), 0o700);
        assert_ne!(mode(&parent), 0o700);
        assert_eq!(mode(&existing), 0o755);
        let _ = std::fs::remove_dir_all(&root);
    }
}
