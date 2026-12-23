//! The logins a Workspace gets: the configuration folders of Claude Code and of `gh`, the host's
//! own, or none (SEC-logins-given-from-host). They take the place of what the
//! Definition mounts for them.

use std::path::{Component, Path, PathBuf};

use brood_devcontainer::{Definition, Mount, MountKind};

use crate::CoreError;
use crate::host_copy::{self, Program};
use crate::logins::{Logins, Source};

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

    /// Its word in a choice of logins (§2).
    pub fn key(self) -> &'static str {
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
    /// The host files the mounts need, which `brood up` creates empty where they are missing:
    /// `gh`'s `hosts.yml` (§3).
    pub files: Vec<PathBuf>,
    /// The folders in the container that a login's mount lies in, which Brood gives to the remote
    /// user where the engine made them: `gh`'s target (§3).
    pub owned: Vec<String>,
    /// The Workspace gets no login (§4).
    pub withheld: bool,
    /// Each mount of the Definition that was left out, and what lies there now, as a sentence (§8).
    pub replaced: Vec<String>,
    /// The host's Claude Code folder, where the Workspace gets that login, and the target of
    /// Claude Code's folder (OPS-claude-data-kept-per-workspace §2, §4).
    pub claude_base: Option<(Option<PathBuf>, String)>,
    /// What the Workspace's data of Claude Code needs, where it gets that login
    /// (OPS-claude-data-kept-per-workspace §2).
    pub claude_data: Option<crate::claude_data::Data>,
    /// The host's entries a new container binds read-only, which must still be there at the
    /// engine's create (OPS-claude-data-kept-per-workspace §6).
    pub read_only: Vec<PathBuf>,
    /// The volume a new container without Claude Code's login keeps its data in, and its target,
    /// which Brood creates and gives to the remote user (OPS-claude-data-kept-per-workspace §8).
    pub claude_volume: Option<(String, String)>,
}

/// `path` without `.` and `..`, its deepest existing ancestor with its symbolic links resolved,
/// and the rest as written: a folder that does not exist yet still compares by where it would lie.
/// Paths compare with `..` removed (SEC-logins-given-from-host §4): a `..` with no name
/// before it is dropped, where `brood_devcontainer::normal` keeps it, since that one cleans paths
/// that may be relative and must not climb out unseen. For an absolute path the two agree once
/// links are resolved, as `/..` is `/`; only a relative path, a bind source of `share`, differs.
pub(crate) fn resolved(path: &Path) -> PathBuf {
    let lexical = without_dots(path);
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

/// Where `resolved` cannot say where `path` ends on the host, and why: at a link that leads
/// nowhere, or below a folder this user may not read. A part that does not exist yet is none.
pub(crate) fn unfollowed(path: &Path) -> Option<(PathBuf, std::io::Error)> {
    for existing in without_dots(path).ancestors() {
        match std::fs::canonicalize(existing) {
            Ok(_) => return None,
            Err(e) if e.kind() != std::io::ErrorKind::NotFound || existing.is_symlink() => {
                return Some((existing.to_path_buf(), e));
            }
            Err(_) => {}
        }
    }
    None
}

/// `path` without `.` and `..`, its links left as they are.
fn without_dots(path: &Path) -> PathBuf {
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
    lexical
}

/// The host's folder of `login`, or why there is none that the engine can bind (§3).
fn host_login(login: Login, env: &dyn Fn(&str) -> Option<String>) -> Result<PathBuf, CoreError> {
    match login.host_folder(env) {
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
    }
}

/// Gives the Workspace of `definition` the logins of `choice` (§3), and withholds the others (§4).
/// It takes each mount out of `definition` that binds a login folder of the host, or that lies
/// where a login goes, and names it. Refuses, before any call to the engine, what would leave the
/// Workspace without a login it is given, and what remains that reaches one it is not.
pub fn apply(
    definition: &mut Definition,
    env: &dyn Fn(&str) -> Option<String>,
    choice: &Logins,
) -> Result<Shared, CoreError> {
    let file = definition.file.display().to_string();
    let refuse = |why: String| CoreError::Workspace(format!("{file}: {why}"));
    // The mounts of the host's own folders, each with its login.
    let mut own: Vec<(Login, Mount)> = Vec::new();
    for mount in std::mem::take(&mut definition.mounts) {
        let source = crate::host_path(&mount).map(resolved);
        let login = source.and_then(|source| {
            let holds = |login: &Login| {
                let folders = candidate_folders(*login, env);
                folders.iter().any(|f| resolved(f) == source)
            };
            Login::ALL.into_iter().find(holds)
        });
        match login {
            Some(login) => own.push((login, mount)),
            None => definition.mounts.push(mount),
        }
    }
    let left_out = |mount: &Mount, now: String| {
        format!(
            "the mount {} → {} of the definition: {now}",
            mount.source.as_deref().unwrap_or("(none)"),
            mount.target
        )
    };
    let mut shared = Shared::default();
    for login in Login::ALL {
        let own = || own.iter().filter(|(l, _)| *l == login).map(|(_, m)| m);
        let given = choice.gives(login);
        if !given && login == Login::Gh {
            let now = || format!("the Workspace gets no login of {}", login.name());
            shared.replaced.extend(own().map(|m| left_out(m, now())));
            continue;
        }
        // Without its login, Claude Code still gets a folder of the Workspace's own at the same
        // place (OPS-claude-data-kept-per-workspace §2, §8).
        let what = match given {
            true => "login",
            false => "folder",
        };
        if definition.remote_env.contains_key(login.variable()) {
            return Err(refuse(format!(
                "remoteEnv: {} would hide the {} {what} this Workspace gets; \
                 set it in containerEnv instead",
                login.variable(),
                login.name()
            )));
        }
        let folder = match given {
            true => Some(host_login(login, env)?),
            false => None,
        };
        // Made where it is missing: the engine binds no missing source.
        shared.folders.extend(folder.clone());
        let named = definition.container_env.get(login.variable());
        let target = match named.filter(|target| !target.is_empty()) {
            Some(target) => target.clone(),
            None => own().next().map_or_else(
                || {
                    let target = login.default_target().to_string();
                    let variable = login.variable().to_string();
                    shared.env.push((variable, target.clone()));
                    target
                },
                |mount| mount.target.clone(),
            ),
        };
        // Brood's own mount lies at the target, or for `gh` at `hosts.yml` in it (§3).
        let file_at = Path::new(&target).join(login.file()).display().to_string();
        let lies_there = |m: &Mount| {
            let at = crate::mount_target(&m.target);
            at == crate::mount_target(&target)
                || (login == Login::Gh && at == crate::mount_target(&file_at))
        };
        if lies_there(&definition.workspace_mount) {
            return Err(refuse(format!(
                "the Workspace's folder takes the place where it gets the {} {what} ({target}); \
                 point {} in containerEnv elsewhere",
                login.name(),
                login.variable()
            )));
        }
        if let Some(added) = shared.mounts.iter().find(|m| {
            let (a, b) = (crate::mount_target(&m.target), crate::mount_target(&target));
            a.starts_with(&b) || b.starts_with(&a)
        }) {
            return Err(refuse(format!(
                "the logins of Claude Code and gh would lie at {} and {}, which overlap; \
                 give each a folder of its own in containerEnv",
                added.target, target
            )));
        }
        let now = || now_at(login, given, &target);
        shared.replaced.extend(own().map(|m| left_out(m, now())));
        definition.mounts.retain(|mount| {
            let is_replaced = lies_there(mount);
            if is_replaced {
                shared.replaced.push(left_out(mount, now()));
            }
            !is_replaced
        });
        match login {
            Login::Claude => {
                // Withheld, the Workspace's own volume is mounted there when its container is
                // created (OPS-claude-data-kept-per-workspace §8).
                if let Some(folder) = &folder {
                    shared.mounts.push(login_mount(folder, target.clone()));
                }
                shared.claude_base = Some((folder, target));
            }
            // `gh`'s login is its `hosts.yml` alone. `gh` writes it in place, so a bind of the
            // file stays shared; its folder and `config.yml` stay the Workspace's own (§3).
            Login::Gh => {
                let Some(folder) = folder else { continue };
                let file = folder.join(login.file());
                let at = Path::new(&target).join(login.file());
                shared.files.push(file.clone());
                shared.owned.push(target.clone());
                shared
                    .mounts
                    .push(login_mount(&file, at.display().to_string()));
            }
        }
    }
    if *choice != Logins::HOST {
        let kept_out = Login::ALL
            .into_iter()
            .filter(|login| *choice.source(*login) != Source::Host);
        refuse_ways(definition, env, &kept_out.collect::<Vec<_>>())?;
    }
    shared.withheld = *choice == Logins::NONE;
    Ok(shared)
}

impl Shared {
    /// Withholds Claude Code's login that the choice gave: the bind of the host's folder goes, and
    /// the Workspace keeps its data in its own volume as where the choice withholds it
    /// (OPS-claude-data-kept-per-workspace §4, §8). False where it had no such login.
    pub(crate) fn withhold_claude(&mut self) -> bool {
        let Some((Some(host), target)) = self.claude_base.clone() else {
            return false;
        };
        let source = host.display().to_string();
        self.mounts
            .retain(|m| !(m.source.as_deref() == Some(source.as_str()) && m.target == target));
        self.folders.retain(|folder| *folder != host);
        let given = now_at(Login::Claude, true, &target);
        let own = now_at(Login::Claude, false, &target);
        for line in &mut self.replaced {
            *line = line.replace(&given, &own);
        }
        self.claude_base = Some((None, target));
        if let Some(data) = &mut self.claude_data {
            data.host = None;
        }
        true
    }
}

/// What lies at `target`, the place of `login`, where the Workspace gets it or not, as the end of
/// the sentence of `logins-replaced`. Only Claude Code's place is kept without its login: its
/// volume lies there (OPS-claude-data-kept-per-workspace §8).
fn now_at(login: Login, given: bool, target: &str) -> String {
    match given {
        true => format!(
            "the Workspace gets the host's {} login at {target}",
            login.name()
        ),
        false => format!(
            "the Workspace gets no login of {}, and its own volume at {target}",
            login.name()
        ),
    }
}

/// A writable bind of the login folder or file `source` at `target`.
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

impl Login {
    /// The variables in which its program takes a login, which a Definition may not read from the
    /// host by `${localEnv:...}` where that login is withheld
    /// (SEC-logins-given-from-host §4).
    pub fn token_variables(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &[
                "ANTHROPIC_API_KEY",
                "ANTHROPIC_AUTH_TOKEN",
                "CLAUDE_CODE_OAUTH_TOKEN",
            ],
            Self::Gh => &[
                "GH_TOKEN",
                "GITHUB_TOKEN",
                "GH_ENTERPRISE_TOKEN",
                "GITHUB_ENTERPRISE_TOKEN",
            ],
        }
    }
}

/// Every folder of the host that may hold `login`: the one its variable names, and the default
/// beside it, since a login may lie in either (§1).
pub(crate) fn candidate_folders(
    login: Login,
    env: &dyn Fn(&str) -> Option<String>,
) -> Vec<PathBuf> {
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

/// Refuses, before any call to the engine, each way of `definition` to the host's logins of `kept_out`
/// (SEC-logins-given-from-host §4): a mount from the host whose source is a login folder,
/// lies in one, or holds one, as `$HOME` does; and one whose source is no absolute path, or any
/// such mount where no login folder can be told. The folder of Brood's settings, which holds the
/// profiles of an older Brood, counts too (§6). The refusal tells the first such mount, and names each login that any of them reaches.
fn refuse_ways(
    definition: &Definition,
    env: &dyn Fn(&str) -> Option<String>,
    kept_out: &[Login],
) -> Result<(), CoreError> {
    let mut first: Option<(&Mount, String)> = None;
    let mut reached: Vec<Login> = Vec::new();
    let own = std::iter::once(&definition.workspace_mount).chain(&definition.mounts);
    for mount in own {
        let Some((why, logins)) = way_to_logins(mount, env, kept_out) else {
            continue;
        };
        first.get_or_insert((mount, why));
        reached.extend(logins);
    }
    let Some((mount, why)) = first else {
        return Ok(());
    };
    Err(CoreError::Logins {
        logins: Login::ALL
            .into_iter()
            .filter(|l| reached.contains(l))
            .collect(),
        message: format!(
            "{}: the mount {} → {} {why}, which this Workspace does not get; --logins (logins in \
             the API) names the logins it gets, as `--logins host` the host's own; read the \
             definition first",
            definition.file.display(),
            mount.source.as_deref().unwrap_or_default(),
            mount.target,
        ),
    })
}

/// How `mount` reaches a login of `kept_out`, and each such login it reaches; `None` where it
/// reaches none. One that brood cannot judge, and one that reaches the profiles of an older
/// Brood, reaches each login kept out.
fn way_to_logins(
    mount: &Mount,
    env: &dyn Fn(&str) -> Option<String>,
    kept_out: &[Login],
) -> Option<(String, Vec<Login>)> {
    // A mount from the host is a bind, or a volume whose source is an absolute path, by the one
    // rule of `host_path` (§4).
    let source = crate::host_path(mount)?;
    if !source.is_absolute() {
        let why = "names no absolute host path, so brood cannot tell whether it reaches a login";
        return Some((why.into(), kept_out.to_vec()));
    }
    let source = resolved(source);
    let mut way: Option<String> = None;
    let mut reached = Vec::new();
    for login in kept_out.iter().copied() {
        let folders = candidate_folders(login, env);
        let why = if folders.is_empty() {
            Some(format!(
                "binds a host path, and brood finds no folder of the host's {} login to keep \
                 out: neither {} nor HOME is set",
                login.name(),
                login.variable()
            ))
        } else {
            folders
                .iter()
                .map(|f| resolved(f))
                .find(|host| source.starts_with(host) || host.starts_with(&source))
                .map(|host| {
                    format!(
                        "reaches the host's {} login ({})",
                        login.name(),
                        host.display()
                    )
                })
        };
        if let Some(why) = why {
            way.get_or_insert(why);
            reached.push(login);
        }
    }
    // The profiles of an older Brood hold a login of each program, so a way to them reaches each
    // one kept out (§6).
    if let Some(folder) = crate::settings::folder(env).map(|f| resolved(&f))
        && (source.starts_with(&folder) || folder.starts_with(&source))
    {
        way.get_or_insert(format!(
            "reaches brood's settings and login profiles ({})",
            folder.display()
        ));
        reached = kept_out.to_vec();
    }
    way.map(|way| (way, reached))
}

/// Refuses, whatever the choice of logins, a mount of `definition` that reaches the host's copy of
/// Claude Code or of `gh`, from which every other Workspace is installed
/// (OPS-programs-brought-from-host-copies §6). One that holds the whole home passes here, to be
/// refused as a mount of the home, whatever the logins (SEC-home-mounted-by-named-folders §1).
pub fn refuse_copy(
    definition: &Definition,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(), CoreError> {
    let copies: Vec<(Program, PathBuf)> = [Program::Claude, Program::Gh]
        .into_iter()
        .filter_map(|p| Some((p, resolved(&host_copy::folder(p, env)?))))
        .collect();
    let home = env("HOME").filter(|h| !h.is_empty());
    let home = home.map(|h| resolved(Path::new(&h)));
    for mount in std::iter::once(&definition.workspace_mount).chain(&definition.mounts) {
        let Some(source) = crate::host_path(mount).map(resolved) else {
            continue;
        };
        let holds_home = home.as_ref().is_some_and(|h| h.starts_with(&source));
        let reached = copies.iter().find(|(_, copy)| {
            source.starts_with(copy) || (copy.starts_with(&source) && !holds_home)
        });
        if let Some((program, copy)) = reached {
            return Err(CoreError::Workspace(format!(
                "{}: the mount {} → {} reaches brood's copy of {} ({}), from which other \
                 Workspaces are installed; no Workspace may reach it, so drop that mount",
                definition.file.display(),
                mount.source.as_deref().unwrap_or_default(),
                mount.target,
                program.name(),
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

/// Creates each of `files` that is missing, empty, with the mode `0600`; its folder is made first by
/// [`create_missing`]. One that exists keeps what it holds and its mode (§3).
pub fn create_missing_files(files: &[PathBuf]) -> Result<(), CoreError> {
    use std::os::unix::fs::OpenOptionsExt;
    for file in files {
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(file);
        match made {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                return Err(CoreError::Io(e));
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    //! Verifies: SEC-logins-given-from-host OPS-programs-brought-from-host-copies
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

    pub(crate) fn definition(mounts: Vec<Mount>, env: &[(&str, &str)]) -> Definition {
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
            host_variables: Vec::new(),
            variables_at_start: Default::default(),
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

    fn choice(text: &str) -> Logins {
        Logins::parse(text).unwrap()
    }

    /// `apply` with the host's logins, on a copy of `definition`.
    fn share(
        definition: &Definition,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Shared, CoreError> {
        apply(&mut definition.clone(), env, &Logins::HOST)
    }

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
                (
                    "/nonexistent/home/u/.config/gh/hosts.yml",
                    "/brood/gh/hosts.yml"
                ),
            ]
        );
        assert!(shared.mounts.iter().all(|m| !m.read_only));
        // `gh`'s folder in the container is the Workspace's own; its file on the host is made.
        assert_eq!(shared.owned, ["/brood/gh"]);
        assert_eq!(
            shared.files,
            [PathBuf::from("/nonexistent/home/u/.config/gh/hosts.yml")]
        );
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
    fn the_hosts_login_takes_the_place_of_the_definitions_mount_and_names_it() {
        let claude = "/nonexistent/home/u/.claude";
        let read_only = Mount {
            kind: MountKind::Volume,
            read_only: true,
            ..bind(claude, "/home/vscode/.claude")
        };
        // Without a variable, the login lies where the definition mounts it, and nowhere else.
        let mut d = definition(vec![bind("/data", "/data"), read_only.clone()], &[]);
        let shared = apply(&mut d, &host(HOME), &Logins::HOST).unwrap();
        assert_eq!(d.mounts, [bind("/data", "/data")]);
        assert_eq!(
            shared.mounts,
            [
                bind(claude, "/home/vscode/.claude"),
                bind(
                    "/nonexistent/home/u/.config/gh/hosts.yml",
                    "/brood/gh/hosts.yml"
                ),
            ]
        );
        assert_eq!(
            shared.env,
            [("GH_CONFIG_DIR".to_string(), "/brood/gh".to_string())]
        );
        assert_eq!(shared.replaced.len(), 1);
        let replaced = &shared.replaced[0];
        assert!(
            replaced.contains(&format!("{claude} → /home/vscode/.claude"))
                && replaced.contains("the host's Claude Code login at /home/vscode/.claude"),
            "{replaced}"
        );
        // The variable names the place before the mount does.
        let mut d = definition(vec![read_only], &[("CLAUDE_CONFIG_DIR", "/cfg")]);
        let shared = apply(&mut d, &host(HOME), &Logins::HOST).unwrap();
        assert_eq!(shown(&shared.mounts)[0], (claude, "/cfg"));
        assert!(d.mounts.is_empty() && shared.replaced[0].contains("login at /cfg"));
    }

    // Verifies: SEC-logins-given-from-host
    #[test]
    fn a_mount_of_broods_settings_reaches_each_login_withheld() {
        // The settings lie outside the home here, so the home's rule cannot stand in for this one:
        // the folder `brood` holds the profiles of an older Brood, with a login of each program (§6).
        let env = host(&[
            ("HOME", "/nonexistent/home/u"),
            ("XDG_CONFIG_HOME", "/nonexistent/c"),
        ]);
        for source in [
            "/nonexistent/c/brood",
            "/nonexistent/c/brood/settings.json",
            "/nonexistent/c/brood/logins",
            "/nonexistent/c/brood/logins/work/gh",
        ] {
            for choice in [Logins::NONE, Logins::parse("host:claude").unwrap()] {
                let mut d = definition(vec![bind(source, "/x")], &[]);
                let error = apply(&mut d, &env, &choice).unwrap_err().to_string();
                assert!(
                    error.contains("→ /x") && error.contains("brood's settings"),
                    "{source} {choice}: {error}"
                );
            }
            // With both logins, nothing is withheld that it could reach.
            let mut d = definition(vec![bind(source, "/x")], &[]);
            apply(&mut d, &env, &Logins::HOST).unwrap();
        }
    }

    // Verifies: SEC-logins-given-from-host
    #[test]
    fn ghs_hosts_file_lies_where_the_definition_mounts_its_folder_and_takes_that_place() {
        let gh = "/nonexistent/home/u/.config/gh";
        let own = bind(gh, "/home/vscode/.config/gh");
        let mut d = definition(vec![own], &[]);
        let shared = apply(&mut d, &host(HOME), &choice("host:gh")).unwrap();
        assert!(d.mounts.is_empty(), "{:?}", d.mounts);
        assert_eq!(
            shared.mounts,
            [bind(
                "/nonexistent/home/u/.config/gh/hosts.yml",
                "/home/vscode/.config/gh/hosts.yml"
            )]
        );
        assert_eq!(shared.owned, ["/home/vscode/.config/gh"]);
        assert!(shared.replaced[0].contains(&format!("{gh} → /home/vscode/.config/gh")));
        // A mount of the definition at the file's place gives way too, and is named.
        let at_file = bind("/data/hosts.yml", "/brood/gh/hosts.yml");
        let mut d = definition(vec![at_file], &[]);
        let shared = apply(&mut d, &host(HOME), &choice("host:gh")).unwrap();
        assert!(d.mounts.is_empty(), "{:?}", d.mounts);
        assert!(
            shared
                .replaced
                .iter()
                .any(|r| r.contains("/data/hosts.yml → /brood/gh/hosts.yml")),
            "{:?}",
            shared.replaced
        );
    }

    #[test]
    fn a_choice_of_one_program_gives_its_login_and_withholds_the_other() {
        let mounts = || {
            vec![
                bind("/nonexistent/home/u/.claude", "/c"),
                bind("/nonexistent/home/u/.config/gh", "/g"),
            ]
        };
        for (text, given, withheld) in [
            ("host:gh", Login::Gh, Login::Claude),
            ("host:claude", Login::Claude, Login::Gh),
        ] {
            let mut d = definition(mounts(), &[]);
            // The variable of `gh`'s login withheld hides nothing; Claude Code's folder hides its
            // own folder, which a Workspace without the login gets
            // (OPS-claude-data-kept-per-workspace §2).
            d.remote_env.insert(withheld.variable().into(), None);
            if withheld == Login::Claude {
                let error = apply(&mut d.clone(), &host(HOME), &choice(text)).unwrap_err();
                assert!(error.to_string().contains("Claude Code folder"), "{error}");
                d.remote_env.clear();
            }
            let shared = apply(&mut d, &host(HOME), &choice(text)).unwrap();
            assert!(d.mounts.is_empty() && !shared.withheld, "{text}");
            let folder = given.host_folder(&host(HOME)).unwrap();
            assert_eq!(shared.folders, std::slice::from_ref(&folder), "{text}");
            assert_eq!(shared.mounts.len(), 1, "{text}");
            // `gh`'s login is its `hosts.yml` alone (§3).
            let source = match given {
                Login::Claude => folder.clone(),
                Login::Gh => folder.join("hosts.yml"),
            };
            assert_eq!(shared.mounts[0].source, Some(source.display().to_string()));
            let named = |what: &str| shared.replaced.iter().any(|r| r.contains(what));
            assert!(named(&format!("gets no login of {}", withheld.name())));
            assert!(named(&format!("the host's {} login", given.name())));
            // Every other way to the one withheld is refused, and none to the one given.
            for login in [given, withheld] {
                let below = login.host_folder(&host(HOME)).unwrap().join("x");
                let mut d = definition(vec![bind(below.to_str().unwrap(), "/x")], &[]);
                let applied = apply(&mut d, &host(HOME), &choice(text));
                assert_eq!(applied.is_err(), login == withheld, "{text}");
            }
            let mut d = definition(vec![bind("/nonexistent/home/u", "/home")], &[]);
            apply(&mut d, &host(HOME), &choice(text)).unwrap_err();
        }
    }

    #[test]
    fn a_withheld_login_is_left_out_where_the_definition_mounts_its_folder() {
        let mut d = definition(
            vec![
                bind("/nonexistent/home/u/.claude", "/c"),
                bind("/data", "/data"),
            ],
            &[],
        );
        let shared = apply(&mut d, &host(HOME), &Logins::NONE).unwrap();
        assert_eq!(d.mounts, [bind("/data", "/data")]);
        assert!(shared.withheld && shared.mounts.is_empty() && shared.env.is_empty());
        assert!(shared.folders.is_empty());
        assert!(
            shared.replaced[0].contains("gets no login of Claude Code"),
            "{:?}",
            shared.replaced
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
    fn another_source_where_a_login_must_go_is_replaced_and_the_workspaces_folder_refused() {
        let mut d = definition(
            vec![bind("/data/cfg", "/cfg/"), bind("/data/gh", "/brood/gh")],
            &[("CLAUDE_CONFIG_DIR", "/cfg")],
        );
        let shared = apply(&mut d, &host(HOME), &Logins::HOST).unwrap();
        assert!(d.mounts.is_empty());
        for (named, what) in shared
            .replaced
            .iter()
            .zip(["/data/cfg → /cfg/", "/data/gh"])
        {
            assert!(named.contains(what), "{named}");
        }
        assert_eq!(shared.replaced.len(), 2);
        let mut d = definition(vec![], &[]);
        d.workspace_mount = bind("/src/alpha", "/brood/gh");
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
        assert_eq!(shared.mounts[0].target, "/c", "{:?}", shared.mounts);
        assert_eq!(shared.replaced.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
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
