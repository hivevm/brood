//! The git configuration a Workspace gets: the host's, as a copy Brood writes and binds read-only at
//! git's system level, or none; and `gh` as git's credential helper for GitHub where the Workspace
//! gets `gh`'s login (SEC-git-config-given-read-only).

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use brood_devcontainer::{Definition, Mount, MountKind};

use crate::CoreError;

/// The label with the choice of git a container was created with (§11).
pub const GIT_LABEL: &str = "brood.git";

/// Where the copy of the host's configuration lies in a container (§8).
pub const HOST_TARGET: &str = "/brood/git/host";

/// The folder in a container that holds what Brood binds of git (§9).
const GIT_TARGET: &str = "/brood/git";

/// The copies of the host's files, each with where git reads it on the host (§1). `credentials`
/// and `~/.git-credentials` are never among them.
const COPIES: [&str; 4] = ["config", "gitconfig", "ignore", "attributes"];

/// The variables by which Brood sets `gh` as git's helper for GitHub (§10).
const HELPER_URLS: [&str; 2] = ["https://github.com", "https://gist.github.com"];

/// A choice of git: the host's configuration, none, or a git profile by its name (§2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Git {
    #[default]
    Host,
    None,
    Profile(String),
}

impl Git {
    /// The choice `text` names: `host`, `none`, or the name of a git profile. A word that can be
    /// no git profile's name is refused by its name (§2, §3). Whether the git profile exists is the
    /// settings' to say.
    pub fn parse(text: &str) -> Result<Self, CoreError> {
        match text {
            "host" => Ok(Self::Host),
            "none" => Ok(Self::None),
            _ => check_name(text)
                .map(|()| Self::Profile(text.into()))
                .map_err(|why| {
                    CoreError::Workspace(format!(
                        "'{text}' is no choice of git: it takes host, none, or a git profile's \
                     name; {why}"
                    ))
                }),
        }
    }
}

impl fmt::Display for Git {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Host => "host",
            Self::None => "none",
            Self::Profile(name) => name,
        })
    }
}

/// What is wrong with `name` as a git profile's: 1 to 32 characters out of `a-z`, `0-9`, and
/// `-`, beginning with a letter, and neither `host` nor `none`. Nor may it name a login or `gh`,
/// so that no key of git names one (§3, §4).
pub(crate) fn check_name(name: &str) -> Result<(), String> {
    let shaped = (1..=32).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !shaped {
        return Err(
            "a git profile's name has 1 to 32 characters out of a-z, 0-9, and -, and \
                    begins with a letter"
                .into(),
        );
    }
    if ["host", "none", "claude", "gh"].contains(&name) {
        return Err(format!("'{name}' cannot name a git profile"));
    }
    Ok(())
}

/// A git profile: the identity it gives git, and the key it signs with (§3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub email: String,
    pub signing_key: Option<String>,
}

/// The git profiles of the value of `git.profiles`, each by its name, or what is wrong with it
/// (§3; API-settings-file-with-program-keys §5).
pub(crate) fn profiles_of(value: &serde_json::Value) -> Result<BTreeMap<String, Profile>, String> {
    let entries = value.as_object().ok_or(
        "it takes an object that gives each git profile's name its name, email, and optional \
         signingKey",
    )?;
    let mut profiles = BTreeMap::new();
    for (profile, fields) in entries {
        check_name(profile)?;
        let fields = fields
            .as_object()
            .ok_or(format!("git profile '{profile}' takes an object"))?;
        if let Some(other) = fields
            .keys()
            .find(|k| !["name", "email", "signingKey"].contains(&k.as_str()))
        {
            return Err(format!("git profile '{profile}' has no field '{other}'"));
        }
        let text = |field: &str| -> Result<Option<String>, String> {
            match fields.get(field) {
                None | Some(serde_json::Value::Null) => Ok(None),
                // Named before its lines' breaks, and never shown.
                Some(serde_json::Value::String(text)) if text.contains("PRIVATE KEY") => {
                    Err(format!(
                        "the {field} of git profile '{profile}' holds a private key, which brood keeps nowhere"
                    ))
                }
                Some(serde_json::Value::String(text)) if text.chars().any(char::is_control) => Err(
                    format!("the {field} of git profile '{profile}' holds a control character"),
                ),
                Some(serde_json::Value::String(text)) => Ok(Some(text.trim().to_string())),
                Some(_) => Err(format!(
                    "the {field} of git profile '{profile}' takes a text"
                )),
            }
        };
        let required = |field: &str| {
            text(field)?.filter(|t| !t.is_empty()).ok_or(format!(
                "git profile '{profile}' needs {}",
                if field == "email" {
                    "an email"
                } else {
                    "a name"
                }
            ))
        };
        let signing_key = text("signingKey")?.filter(|k| !k.is_empty());
        if let Some(key) = &signing_key {
            check_signing_key(key).map_err(|why| format!("the signingKey of '{profile}' {why}"))?;
        }
        profiles.insert(
            profile.clone(),
            Profile {
                name: required("name")?,
                email: required("email")?,
                signing_key,
            },
        );
    }
    Ok(profiles)
}

/// Whether `key` is an SSH public key, else an OpenPGP key ID or fingerprint; `None` for neither.
fn ssh_key(key: &str) -> Option<bool> {
    const TYPES: [&str; 8] = [
        "ssh-ed25519",
        "ssh-rsa",
        "ssh-dss",
        "ecdsa-sha2-nistp256",
        "ecdsa-sha2-nistp384",
        "ecdsa-sha2-nistp521",
        "sk-ssh-ed25519@openssh.com",
        "sk-ecdsa-sha2-nistp256@openssh.com",
    ];
    let mut words = key.split_whitespace();
    let ssh = words.next().is_some_and(|kind| TYPES.contains(&kind))
        && words.next().is_some_and(|body| {
            body.len() >= 16
                && body
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c))
        });
    // gpg shows a fingerprint in groups of four, which counts as written without the spaces.
    let joined: String = key.split_whitespace().collect();
    let hex = joined.strip_prefix("0x").unwrap_or(&joined);
    let openpgp =
        [8, 16, 40, 64].contains(&hex.len()) && hex.chars().all(|c| c.is_ascii_hexdigit());
    match (ssh, openpgp) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    }
}

/// What is wrong with `key` as a signing key: it holds a private key, or is neither an SSH public
/// key nor an OpenPGP key ID or fingerprint (§3).
fn check_signing_key(key: &str) -> Result<(), String> {
    if key.contains("PRIVATE KEY") {
        return Err("holds a private key, which brood keeps nowhere".into());
    }
    ssh_key(key).map(|_| ()).ok_or(
        "takes an SSH public key, such as ssh-ed25519 AAAA…, or an OpenPGP key ID or fingerprint"
            .into(),
    )
}

/// The text of a git profile's `config`: the host's `system` first, then the identity, and the
/// signing key with its format; never `commit.gpgSign` or `tag.gpgSign` (§6).
fn profile_text(profile: &Profile) -> String {
    let quoted = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    let mut text = format!(
        "[include]\n\tpath = {HOST_TARGET}/system\n[user]\n\tname = {}\n\temail = {}\n",
        quoted(&profile.name),
        quoted(&profile.email)
    );
    if let Some(key) = &profile.signing_key {
        let (key, format) = match ssh_key(key) {
            Some(true) => (format!("key::{key}"), "ssh"),
            // gpg takes an ID or a fingerprint without its spaces in every form.
            _ => (key.split_whitespace().collect(), "openpgp"),
        };
        text.push_str(&format!(
            "\tsigningKey = {}\n[gpg]\n\tformat = {format}\n",
            quoted(&key)
        ));
    }
    text
}

/// Writes the file of the git profile `name` anew, by a rename, in a folder of the mode `0700`
/// (§6, §7).
pub(crate) fn write_profile(git: &Path, name: &str, profile: &Profile) -> Result<(), CoreError> {
    let refused = |e: std::io::Error| {
        CoreError::Workspace(format!(
            "cannot write the file of git profile '{name}': {e}"
        ))
    };
    let dir = git.join(name);
    for dir in [git, dir.as_path()] {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(refused)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(refused)?;
    }
    write_by_rename(&dir.join("config"), profile_text(profile).as_bytes()).map_err(refused)
}

/// Writes the file of each git profile in `now` whose text differs from what it holds, and removes
/// the folder of each one of `before` that `now` lacks (§6; API-settings-file-with-program-keys
/// §9).
pub(crate) fn write_changed_profiles(
    env: &dyn Fn(&str) -> Option<String>,
    before: &std::collections::BTreeSet<String>,
    now: &BTreeMap<String, Profile>,
) -> Result<(), CoreError> {
    let Some(git) = folder(env) else {
        return Ok(());
    };
    for (name, profile) in now {
        let held = std::fs::read_to_string(git.join(name).join("config")).ok();
        if held.as_deref() != Some(profile_text(profile).as_str()) {
            write_profile(&git, name, profile)?;
        }
    }
    // Only a name a git profile may have names a folder of one, never `host`.
    for name in before
        .iter()
        .filter(|n| !now.contains_key(*n) && check_name(n).is_ok())
    {
        match std::fs::remove_dir_all(git.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(CoreError::Workspace(format!(
                    "cannot remove the folder of git profile '{name}': {e}"
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Each git profile the label of a container of Brood names, running or not, with its Workspace
/// (§12).
pub async fn profiles_named<B: crate::Backend>(
    backend: &B,
) -> Result<Vec<(String, String)>, CoreError> {
    let containers = backend.list(crate::workspace::NAME_LABEL).await?;
    Ok(containers
        .into_iter()
        .filter_map(|c| {
            let Ok(Git::Profile(profile)) = Git::parse(c.labels.get(GIT_LABEL)?) else {
                return None;
            };
            let workspace = c.labels.get(crate::workspace::NAME_LABEL)?.clone();
            Some((profile, workspace))
        })
        .collect())
}

/// The refusal of a choice of the git profile `name`, which the settings do not hold (§2).
fn no_profile(name: &str, profiles: &BTreeMap<String, Profile>) -> CoreError {
    let held = if profiles.is_empty() {
        "holds none".to_string()
    } else {
        let names: Vec<&str> = profiles.keys().map(String::as_str).collect();
        format!("holds {}", names.join(", "))
    };
    CoreError::Workspace(format!(
        "no git profile is named '{name}': the setting git.profiles {held}; `brood settings \
         git.profiles <json>` sets them"
    ))
}

/// The target in a container of the folder of the git profile it chose (§8).
pub const PROFILE_TARGET: &str = "/brood/git/profile";

/// The choice of git that the label of a container names; `None` where Brood made it before the
/// label. A label that is no choice is refused by its text, with `brood rm <name>`, unless a
/// rebuild names a choice (`chosen`) and so makes the container anew (§11).
pub(crate) fn git_of_label(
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

/// The folder `brood/git` under the host user's configuration.
fn folder(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    crate::settings::folder(env).map(|brood| brood.join("git"))
}

/// The copy of the host's configuration, `brood/git/host` (§5).
pub(crate) fn host_copy(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    folder(env).map(|git| git.join("host"))
}

/// Each file of the host that git reads as global, by the name of its copy (§1).
fn host_files(env: &dyn Fn(&str) -> Option<String>) -> Vec<(&'static str, PathBuf)> {
    let absolute = |name: &str| env(name).filter(|v| v.starts_with('/')).map(PathBuf::from);
    let home = absolute("HOME");
    let git = absolute("XDG_CONFIG_HOME")
        .or_else(|| home.as_ref().map(|h| h.join(".config")))
        .map(|config| config.join("git"));
    let mut files = Vec::new();
    for name in COPIES {
        let file = match name {
            "gitconfig" => home.as_ref().map(|h| h.join(".gitconfig")),
            _ => git.as_ref().map(|g| g.join(name)),
        };
        files.extend(file.map(|f| (name, f)));
    }
    files
}

/// The text of `system`, which git reads at the system level: the image's own file, the copies of
/// `ignore` and `attributes` where the host has them, then the copies of `config` and `gitconfig`,
/// so that the later wins (§5).
fn system_text(copied: &[&str]) -> String {
    let mut text = String::from("[include]\n\tpath = /etc/gitconfig\n");
    let has = |name: &str| copied.contains(&name);
    if has("ignore") || has("attributes") {
        text.push_str("[core]\n");
    }
    if has("ignore") {
        text.push_str(&format!("\texcludesFile = {HOST_TARGET}/ignore\n"));
    }
    if has("attributes") {
        text.push_str(&format!("\tattributesFile = {HOST_TARGET}/attributes\n"));
    }
    for name in ["config", "gitconfig"] {
        text.push_str(&format!("[include]\n\tpath = {HOST_TARGET}/{name}\n"));
    }
    text
}

/// Writes the copy of the host's configuration anew: a copy of each file of clause 1 the host has,
/// and none of one it no longer has, and the file `system`. Each folder has the mode `0700` and
/// each file `0600`, each written by a rename, so that a reader sees the old file or the new one
/// whole. No copy's content reaches an error (§5, §7).
#[cfg(test)]
pub(crate) fn write_host_copy(env: &dyn Fn(&str) -> Option<String>) -> Result<PathBuf, CoreError> {
    HostCopy::of(env).write()
}

/// Where the copy of the host's configuration lies, and the host's files it copies, as the host's
/// environment names them when a start is planned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostCopy {
    git: Option<PathBuf>,
    files: Vec<(&'static str, PathBuf)>,
}

impl HostCopy {
    pub(crate) fn of(env: &dyn Fn(&str) -> Option<String>) -> Self {
        Self {
            git: folder(env),
            files: host_files(env),
        }
    }

    /// Writes the copy anew, by clauses 5 and 7.
    pub(crate) fn write(&self) -> Result<PathBuf, CoreError> {
        write_copy(self.git.as_deref(), &self.files)
    }

    /// Writes what a start of a container with the choice `git` binds: the copy for `host` and for
    /// a git profile, and the git profile's file. That one is read from the settings as they are,
    /// under their lock, so that a start never writes back what a change replaced or brings back
    /// what it removed. Where they hold it no longer, the container `workspace` is refused, naming
    /// the rebuild that makes it anew (§5, §6, §11).
    pub(crate) fn write_for(&self, git: &Git, workspace: &str) -> Result<(), CoreError> {
        let Git::Profile(name) = git else {
            return match git {
                Git::None => Ok(()),
                _ => self.write().map(|_| ()),
            };
        };
        let folder = self.git.as_deref().ok_or_else(|| {
            CoreError::Workspace("cannot write the file of a git profile: no HOME".into())
        })?;
        let brood = folder.parent().unwrap_or(folder);
        let _lock = crate::settings::lock(brood, "settings.lock").map_err(|e| {
            CoreError::Workspace(format!("cannot read the git profile '{name}': {e}"))
        })?;
        let values = crate::settings::read_object(&brood.join("settings.json"))
            .map_err(|e| CoreError::Workspace(e.to_string()))?;
        let profiles = values
            .get(crate::settings::GIT_PROFILES)
            .and_then(|value| profiles_of(value).ok())
            .unwrap_or_default();
        let profile = profiles.get(name).ok_or_else(|| {
            CoreError::Workspace(format!(
                "the container of '{workspace}' has the git profile '{name}', which the setting \
                 git.profiles no longer holds; `brood rebuild {workspace} --git <choice>` makes \
                 it anew with a choice"
            ))
        })?;
        self.write()?;
        write_profile(folder, name, profile)
    }
}

fn write_copy(git: Option<&Path>, files: &[(&'static str, PathBuf)]) -> Result<PathBuf, CoreError> {
    let refused = |what: &str, e: std::io::Error| {
        CoreError::Workspace(format!(
            "cannot write the copy of git's configuration {what}: {e}"
        ))
    };
    let git = git.ok_or_else(|| {
        CoreError::Workspace("cannot write the copy of git's configuration: no HOME".into())
    })?;
    let host = git.join("host");
    for dir in [git, host.as_path()] {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|e| refused(&format!("in {}", dir.display()), e))?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| refused(&format!("in {}", dir.display()), e))?;
    }
    let mut copied = Vec::new();
    for (name, file) in files.iter().cloned() {
        let copy = host.join(name);
        match std::fs::metadata(&file) {
            Ok(meta) if meta.is_file() => {
                let content = std::fs::read(&file)
                    .map_err(|e| refused(&format!("from {}", file.display()), e))?;
                write_by_rename(&copy, &content)
                    .map_err(|e| refused(&format!("to {}", copy.display()), e))?;
                copied.push(name);
            }
            _ => match std::fs::remove_file(&copy) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(refused(&format!("of {}", copy.display()), e));
                }
                _ => {}
            },
        }
    }
    let system = host.join("system");
    write_by_rename(&system, system_text(&copied).as_bytes())
        .map_err(|e| refused(&format!("to {}", system.display()), e))?;
    Ok(host)
}

/// Writes `content` to `file` by a rename of a file of the mode `0600` beside it.
fn write_by_rename(file: &Path, content: &[u8]) -> std::io::Result<()> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    // A name of its own for each write, so that two starts at once each rename a whole file. It
    // lies in `brood/git`, beside the folder a container binds, so that a start that is killed
    // leaves no part of a copy where a Workspace sees it; a rename stays on one file system.
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = file.parent().unwrap_or(Path::new("/"));
    let outside = folder.parent().unwrap_or(folder);
    let bound = folder.file_name().unwrap_or_default().to_string_lossy();
    let temporary = outside.join(format!(".{bound}-{name}.{}.{n}.new", std::process::id()));
    let written = (|| {
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)?;
        out.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        out.write_all(content)?;
        out.sync_all()?;
        std::fs::rename(&temporary, file)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// Whether a variable named `name` is one of git's that Brood sets for GitHub's helper (§10).
fn is_helper_variable(name: &str) -> bool {
    name == "GIT_CONFIG_COUNT"
        || ["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

/// The mounts and the variables of git that a new container gets (§8, §10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Given {
    pub mounts: Vec<Mount>,
    pub env: Vec<(String, String)>,
}

/// What a Workspace of `definition` gets of git by `git`, and with `gh` where it gets `gh`'s login:
/// the mounts and the variables. Refuses, before the engine, a Definition that sets what Brood
/// sets, or mounts at, in, or around `/brood/git` (§8, §9, §10).
pub(crate) fn apply(
    definition: &Definition,
    env: &dyn Fn(&str) -> Option<String>,
    (git, profiles): (&Git, &BTreeMap<String, Profile>),
    gh: bool,
) -> Result<Given, CoreError> {
    let file = definition.file.display();
    let set = |name: &str| {
        definition.container_env.contains_key(name) || definition.remote_env.contains_key(name)
    };
    let names = || {
        definition
            .container_env
            .keys()
            .chain(definition.remote_env.keys())
    };
    let mut mounts = Vec::new();
    let mut variables = Vec::new();
    if let Git::Profile(name) = git
        && !profiles.contains_key(name)
    {
        return Err(no_profile(name, profiles));
    }
    if *git != Git::None {
        if let Some(name) = ["GIT_CONFIG_SYSTEM", "GIT_CONFIG_NOSYSTEM"]
            .into_iter()
            .find(|n| set(n))
        {
            return Err(CoreError::Workspace(format!(
                "{file}: the definition sets {name}, and brood gives git the host's configuration \
                 at the system level; --git none (git in the API) starts it without"
            )));
        }
        let around = |target: &str| crate::home::overlap(Path::new(target), Path::new(GIT_TARGET));
        let own = std::iter::once(&definition.workspace_mount).chain(&definition.mounts);
        if let Some(mount) = own.into_iter().find(|m| around(&m.target)) {
            return Err(CoreError::Workspace(format!(
                "{file}: a mount at {} lies at, in, or around {GIT_TARGET}, where brood binds the \
                 host's git configuration; --git none (git in the API) starts it without",
                mount.target
            )));
        }
        let host = host_copy(env).ok_or_else(|| {
            CoreError::Workspace(
                "the host names no HOME for git's configuration; --git none (git in the API) \
                 starts it without"
                    .into(),
            )
        })?;
        mounts.push(Mount {
            kind: MountKind::Bind,
            source: Some(host.display().to_string()),
            target: HOST_TARGET.into(),
            read_only: true,
            subpath: None,
            tmpfs: Default::default(),
        });
        let bind = |source: PathBuf, target: &str| Mount {
            kind: MountKind::Bind,
            source: Some(source.display().to_string()),
            target: target.into(),
            read_only: true,
            subpath: None,
            tmpfs: Default::default(),
        };
        let system = match git {
            // The git profile's folder alone, beside the host's copy that it includes (§8, §13).
            Git::Profile(name) => {
                let folder = host.with_file_name(name);
                mounts.push(bind(folder, PROFILE_TARGET));
                format!("{PROFILE_TARGET}/config")
            }
            _ => format!("{HOST_TARGET}/system"),
        };
        variables.push(("GIT_CONFIG_SYSTEM".to_string(), system));
    }
    if gh {
        if let Some(name) = names().find(|n| is_helper_variable(n)) {
            return Err(CoreError::Workspace(format!(
                "{file}: the definition sets {name}, and brood sets gh as git's credential helper \
                 for GitHub by GIT_CONFIG_COUNT and its pairs, where the Workspace gets gh's login"
            )));
        }
        variables.extend(helper_variables());
    }
    Ok(Given {
        mounts,
        env: variables,
    })
}

/// The variables that set `gh` as git's only credential helper for GitHub: for each URL, an empty
/// helper that drops those before it, then `gh`'s (§10).
fn helper_variables() -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for url in HELPER_URLS {
        let key = format!("credential.{url}.helper");
        pairs.push((key.clone(), String::new()));
        pairs.push((key, "!gh auth git-credential".to_string()));
    }
    let mut variables = vec![("GIT_CONFIG_COUNT".to_string(), pairs.len().to_string())];
    for (n, (key, value)) in pairs.into_iter().enumerate() {
        variables.push((format!("GIT_CONFIG_KEY_{n}"), key));
        variables.push((format!("GIT_CONFIG_VALUE_{n}"), value));
    }
    variables
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-git-config-given-read-only
    use super::*;

    struct Home(PathBuf);

    impl Home {
        fn new(case: &str) -> Self {
            let home =
                std::env::temp_dir().join(format!("brood-git-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            std::fs::create_dir_all(home.join(".config/git")).unwrap();
            Self(home)
        }

        fn env(&self) -> impl Fn(&str) -> Option<String> + use<> {
            let home = self.0.display().to_string();
            move |name| (name == "HOME").then(|| home.clone())
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_choice_is_host_or_none_and_another_word_is_refused_by_name() {
        assert_eq!(Git::parse("host").unwrap(), Git::Host);
        assert_eq!(Git::parse("none").unwrap(), Git::None);
        assert_eq!(Git::parse("work").unwrap(), Git::Profile("work".into()));
        for word in ["Work", "9to5", "claude", "gh", "a_b", ""] {
            let error = Git::parse(word).unwrap_err().to_string();
            assert!(error.contains(&format!("'{word}'")), "{error}");
        }
        assert_eq!(Git::default().to_string(), "host");
    }

    #[test]
    fn an_unreadable_label_is_refused_with_brood_rm_unless_a_rebuild_chooses() {
        let labels = HashMap::from([(GIT_LABEL.to_string(), "Work!".to_string())]);
        let error = git_of_label(&labels, "alpha", false)
            .unwrap_err()
            .to_string();
        for said in [GIT_LABEL, "'Work!'", "brood rm alpha", "--git <choice>"] {
            assert!(error.contains(said), "{said}: {error}");
        }
        assert_eq!(git_of_label(&labels, "alpha", true).unwrap(), None);
        assert_eq!(git_of_label(&HashMap::new(), "alpha", false).unwrap(), None);
        let host = HashMap::from([(GIT_LABEL.to_string(), "none".to_string())]);
        assert_eq!(
            git_of_label(&host, "alpha", false).unwrap(),
            Some(Git::None)
        );
    }

    #[test]
    fn the_copy_holds_the_four_files_never_credentials_and_drops_one_the_host_removed() {
        let home = Home::new("copy");
        let env = home.env();
        let git = home.0.join(".config/git");
        std::fs::write(git.join("config"), "[user]\n\tname = Host\n").unwrap();
        std::fs::write(home.0.join(".gitconfig"), "[core]\n\teditor = vi\n").unwrap();
        std::fs::write(git.join("ignore"), "*.log\n").unwrap();
        std::fs::write(git.join("attributes"), "*.png binary\n").unwrap();
        std::fs::write(git.join("credentials"), "https://u:secret@github.com\n").unwrap();
        std::fs::write(home.0.join(".git-credentials"), "https://u:secret@x\n").unwrap();
        let copy = write_host_copy(&env).unwrap();
        assert_eq!(copy, home.0.join(".config/brood/git/host"));
        let mut names: Vec<String> = std::fs::read_dir(&copy)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["attributes", "config", "gitconfig", "ignore", "system"]
        );
        assert_eq!(
            std::fs::read_to_string(copy.join("config")).unwrap(),
            "[user]\n\tname = Host\n"
        );
        for file in std::fs::read_dir(&copy).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            assert!(!text.contains("secret"), "{text}");
        }
        // The modes: 0700 for each folder, 0600 for each file.
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&copy), 0o700);
        assert_eq!(mode(copy.parent().unwrap()), 0o700);
        for name in ["config", "system"] {
            assert_eq!(mode(&copy.join(name)), 0o600, "{name}");
        }
        // A file the host removed is gone from the copy, and `system` no longer names it.
        std::fs::remove_file(git.join("ignore")).unwrap();
        std::fs::remove_file(home.0.join(".gitconfig")).unwrap();
        write_host_copy(&env).unwrap();
        assert!(!copy.join("ignore").exists() && !copy.join("gitconfig").exists());
        let system = std::fs::read_to_string(copy.join("system")).unwrap();
        assert!(!system.contains("excludesFile"), "{system}");
        // The host's own files are as they were.
        assert_eq!(
            std::fs::read_to_string(git.join("config")).unwrap(),
            "[user]\n\tname = Host\n"
        );
    }

    #[test]
    fn a_fault_of_the_copy_names_no_content_and_leaves_no_part_in_the_bound_folder() {
        let home = Home::new("fault");
        let env = home.env();
        let marker = "MARKER-OF-THE-HOST";
        std::fs::write(
            home.0.join(".gitconfig"),
            format!("[user]\n\tname = {marker}\n"),
        )
        .unwrap();
        let copy = write_host_copy(&env).unwrap();
        // `system` cannot be replaced by a file now.
        std::fs::remove_file(copy.join("system")).unwrap();
        std::fs::create_dir(copy.join("system")).unwrap();
        let error = write_host_copy(&env).unwrap_err().to_string();
        assert!(
            error.contains("system") && !error.contains(marker),
            "{error}"
        );
        let parts = |dir: &Path| {
            std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".new"))
                .collect::<Vec<_>>()
        };
        assert_eq!(parts(&copy), Vec::<String>::new());
        assert_eq!(parts(copy.parent().unwrap()), Vec::<String>::new());
    }

    #[test]
    fn system_includes_the_images_file_names_the_copies_then_config_then_gitconfig() {
        let text = system_text(&["config", "gitconfig", "ignore", "attributes"]);
        let at = |what: &str| text.find(what).unwrap_or_else(|| panic!("{what}: {text}"));
        assert!(at("path = /etc/gitconfig") < at("excludesFile = /brood/git/host/ignore"));
        assert!(at("excludesFile") < at("attributesFile = /brood/git/host/attributes"));
        assert!(at("attributesFile") < at("path = /brood/git/host/config"));
        assert!(at("/brood/git/host/config") < at("path = /brood/git/host/gitconfig"));
        let bare = system_text(&[]);
        assert!(!bare.contains("[core]"), "{bare}");
    }

    fn definition(env: &[(&str, &str)], mounts: &[&str]) -> Definition {
        let volume = |target: &&str| Mount {
            kind: MountKind::Volume,
            source: Some("v".into()),
            target: target.to_string(),
            read_only: false,
            subpath: None,
            tmpfs: Default::default(),
        };
        crate::claude::tests::definition(mounts.iter().map(volume).collect(), env)
    }

    #[test]
    fn host_binds_the_copy_read_only_and_names_its_system_file_and_none_adds_nothing() {
        let home = Home::new("mounts");
        let env = home.env();
        let Given {
            mounts,
            env: variables,
        } = apply(
            &definition(&[], &[]),
            &env,
            (&Git::Host, &BTreeMap::new()),
            false,
        )
        .unwrap();
        assert_eq!(mounts.len(), 1);
        let mount = &mounts[0];
        assert_eq!(mount.target, HOST_TARGET);
        assert!(mount.read_only && mount.kind == MountKind::Bind);
        let copy = home.0.join(".config/brood/git/host").display().to_string();
        assert_eq!(mount.source.as_deref(), Some(copy.as_str()));
        assert_eq!(
            variables,
            [(
                "GIT_CONFIG_SYSTEM".to_string(),
                "/brood/git/host/system".to_string()
            )]
        );
        assert!(variables.iter().all(|(n, _)| n != "GIT_CONFIG_GLOBAL"));
        let Given {
            mounts,
            env: variables,
        } = apply(
            &definition(&[], &[]),
            &env,
            (&Git::None, &BTreeMap::new()),
            false,
        )
        .unwrap();
        assert!(mounts.is_empty() && variables.is_empty());
    }

    #[test]
    fn a_definition_that_sets_what_brood_sets_or_mounts_at_brood_git_is_refused_for_host() {
        let home = Home::new("conflicts");
        let env = home.env();
        for (d, says) in [
            (
                definition(&[("GIT_CONFIG_SYSTEM", "/x")], &[]),
                "GIT_CONFIG_SYSTEM",
            ),
            (
                definition(&[("GIT_CONFIG_NOSYSTEM", "1")], &[]),
                "GIT_CONFIG_NOSYSTEM",
            ),
            (definition(&[], &["/brood/git"]), "/brood/git"),
            (definition(&[], &["/brood/git/host/x"]), "/brood/git/host/x"),
            (definition(&[], &["/brood"]), "at /brood "),
            (definition(&[], &["/"]), "at / "),
        ] {
            let error = apply(&d, &env, (&Git::Host, &BTreeMap::new()), false)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains(says) && error.contains("--git none"),
                "{error}"
            );
            assert!(
                apply(&d, &env, (&Git::None, &BTreeMap::new()), false).is_ok(),
                "{says}"
            );
        }
        // A remoteEnv counts as well, and a mount beside it passes.
        let mut d = definition(&[], &["/brood/gitx", "/data"]);
        assert!(apply(&d, &env, (&Git::Host, &BTreeMap::new()), false).is_ok());
        d.remote_env
            .insert("GIT_CONFIG_SYSTEM".into(), Some("/x".into()));
        assert!(apply(&d, &env, (&Git::Host, &BTreeMap::new()), false).is_err());
    }

    #[test]
    fn ghs_login_sets_gh_as_gits_only_helper_for_github_for_each_choice() {
        let home = Home::new("helper");
        let env = home.env();
        let expected = [
            ("GIT_CONFIG_COUNT", "4"),
            ("GIT_CONFIG_KEY_0", "credential.https://github.com.helper"),
            ("GIT_CONFIG_VALUE_0", ""),
            ("GIT_CONFIG_KEY_1", "credential.https://github.com.helper"),
            ("GIT_CONFIG_VALUE_1", "!gh auth git-credential"),
            (
                "GIT_CONFIG_KEY_2",
                "credential.https://gist.github.com.helper",
            ),
            ("GIT_CONFIG_VALUE_2", ""),
            (
                "GIT_CONFIG_KEY_3",
                "credential.https://gist.github.com.helper",
            ),
            ("GIT_CONFIG_VALUE_3", "!gh auth git-credential"),
        ]
        .map(|(n, v)| (n.to_string(), v.to_string()));
        for git in [Git::Host, Git::None] {
            let Given { env: variables, .. } =
                apply(&definition(&[], &[]), &env, (&git, &BTreeMap::new()), true).unwrap();
            let helper: Vec<_> = variables
                .into_iter()
                .filter(|(n, _)| is_helper_variable(n))
                .collect();
            assert_eq!(helper, expected, "{git}");
            let Given { env: without, .. } =
                apply(&definition(&[], &[]), &env, (&git, &BTreeMap::new()), false).unwrap();
            assert!(without.iter().all(|(n, _)| !is_helper_variable(n)), "{git}");
        }
        // A Definition that sets one of them is refused where Brood sets them, and starts without.
        for name in ["GIT_CONFIG_COUNT", "GIT_CONFIG_KEY_0", "GIT_CONFIG_VALUE_7"] {
            let d = definition(&[(name, "x")], &[]);
            let error = apply(&d, &env, (&Git::None, &BTreeMap::new()), true)
                .unwrap_err()
                .to_string();
            assert!(error.contains(name), "{error}");
            assert!(apply(&d, &env, (&Git::None, &BTreeMap::new()), false).is_ok());
        }
    }

    const SSH: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIExample me@host";

    fn profiles(value: serde_json::Value) -> BTreeMap<String, Profile> {
        profiles_of(&value).unwrap()
    }

    #[test]
    fn a_profiles_file_includes_the_host_sets_the_identity_and_the_key_and_never_signs() {
        let of = |key: Option<&str>| {
            profile_text(&Profile {
                name: "Me \"Work\"".into(),
                email: "me@work.example".into(),
                signing_key: key.map(Into::into),
            })
        };
        let bare = of(None);
        assert!(
            bare.starts_with("[include]\n\tpath = /brood/git/host/system\n[user]\n"),
            "{bare}"
        );
        assert!(bare.contains("\tname = \"Me \\\"Work\\\"\"\n"), "{bare}");
        assert!(bare.contains("\temail = \"me@work.example\"\n"), "{bare}");
        assert!(
            !bare.contains("signingKey") && !bare.contains("[gpg]"),
            "{bare}"
        );
        let ssh = of(Some(SSH));
        assert!(
            ssh.contains(&format!("\tsigningKey = \"key::{SSH}\"\n")),
            "{ssh}"
        );
        assert!(ssh.contains("[gpg]\n\tformat = ssh\n"), "{ssh}");
        let openpgp = of(Some("0x3AA5C34371567BD2"));
        assert!(
            openpgp.contains("\tsigningKey = \"0x3AA5C34371567BD2\"\n"),
            "{openpgp}"
        );
        assert!(openpgp.contains("\tformat = openpgp\n"), "{openpgp}");
        for text in [bare, ssh, openpgp] {
            assert!(!text.to_lowercase().contains("gpgsign"), "{text}");
        }
    }

    #[test]
    fn a_profile_that_breaks_the_rules_is_refused_by_what_is_wrong() {
        use serde_json::json;
        let fine =
            profiles(json!({ "work": { "name": "Me", "email": "me@x", "signingKey": SSH } }));
        assert_eq!(fine["work"].signing_key.as_deref(), Some(SSH));
        // A fingerprint as gpg shows it, in groups of four.
        let spaced = "3AA5 C343 7156 7BD2 3AA5  C343 7156 7BD2 3AA5 C343";
        let key = json!({ "work": { "name": "Me", "email": "me@x", "signingKey": spaced } });
        assert!(profiles_of(&key).is_ok());
        let spaced = Profile {
            name: "Me".into(),
            email: "me@x".into(),
            signing_key: Some("3AA5 C343  7156 7BD2".into()),
        };
        let text = profile_text(&spaced);
        assert!(
            text.contains("\tsigningKey = \"3AA5C34371567BD2\"\n"),
            "{text}"
        );
        let private = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA\n-----END \
                       OPENSSH PRIVATE KEY-----";
        for (value, says) in [
            (json!([]), "takes an object"),
            (json!({ "Work": { "name": "Me", "email": "me@x" } }), "a-z"),
            (
                json!({ "host": { "name": "Me", "email": "me@x" } }),
                "'host'",
            ),
            (json!({ "gh": { "name": "Me", "email": "me@x" } }), "'gh'"),
            (
                json!({ "claude": { "name": "Me", "email": "me@x" } }),
                "'claude'",
            ),
            (
                json!({ "work": { "name": "", "email": "me@x" } }),
                "needs a name",
            ),
            (json!({ "work": { "name": "Me" } }), "needs an email"),
            (
                json!({ "work": { "name": "Me\n[core]", "email": "me@x" } }),
                "control character",
            ),
            (
                json!({ "work": { "name": "Me", "email": "me@x", "signingKey": private } }),
                "private key",
            ),
            (
                json!({ "work": { "name": "Me", "email": "me@x", "signingKey": "hello" } }),
                "SSH public key",
            ),
            (
                json!({ "work": { "name": "Me", "email": "me@x", "gpgSign": true } }),
                "'gpgSign'",
            ),
            (
                json!({ "work": { "name": 1, "email": "me@x" } }),
                "takes a text",
            ),
        ] {
            let error = profiles_of(&value).unwrap_err();
            assert!(error.contains(says), "{says}: {error}");
            assert!(!error.contains("b3BlbnNzaC1rZXktdjEAAAAA"), "{error}");
        }
    }

    #[test]
    fn a_profile_binds_its_folder_alone_beside_the_copy_and_names_its_config() {
        use serde_json::json;
        let home = Home::new("profile");
        let env = home.env();
        let known = profiles(json!({
            "work": { "name": "Me", "email": "me@work" },
            "play": { "name": "Me", "email": "me@play" },
        }));
        let work = Git::Profile("work".into());
        let Given {
            mounts,
            env: variables,
        } = apply(&definition(&[], &[]), &env, (&work, &known), false).unwrap();
        let brood = home.0.join(".config/brood/git");
        let bound: Vec<_> = mounts
            .iter()
            .map(|m| (m.source.clone().unwrap(), m.target.as_str(), m.read_only))
            .collect();
        assert_eq!(
            bound,
            [
                (brood.join("host").display().to_string(), HOST_TARGET, true),
                (
                    brood.join("work").display().to_string(),
                    PROFILE_TARGET,
                    true
                ),
            ]
        );
        assert_eq!(
            variables,
            [(
                "GIT_CONFIG_SYSTEM".to_string(),
                "/brood/git/profile/config".to_string()
            )]
        );
        // A name of no git profile is refused by its name, and names those there are.
        let error = apply(
            &definition(&[], &[]),
            &env,
            (&Git::Profile("home".into()), &known),
            false,
        )
        .unwrap_err()
        .to_string();
        for said in ["'home'", "git.profiles", "play, work"] {
            assert!(error.contains(said), "{said}: {error}");
        }
        // A git profile reads the host's configuration too, so what conflicts with it conflicts.
        let d = definition(&[("GIT_CONFIG_SYSTEM", "/x")], &[]);
        assert!(apply(&d, &env, (&work, &known), false).is_err());
    }

    #[test]
    fn a_change_writes_each_changed_profile_and_removes_a_removed_ones_folder() {
        use serde_json::json;
        let home = Home::new("changed");
        let env = home.env();
        let brood = home.0.join(".config/brood/git");
        let before = profiles(json!({
            "work": { "name": "Me", "email": "me@work" },
            "play": { "name": "Me", "email": "me@play" },
        }));
        let names = |p: &BTreeMap<String, Profile>| p.keys().cloned().collect();
        write_changed_profiles(&env, &Default::default(), &before).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&brood.join("work")), 0o700);
        assert_eq!(mode(&brood.join("work/config")), 0o600);
        // The folder a container binds stays the same folder, so that it sees the new file.
        let inode = |p: &Path| std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(p).unwrap());
        let folder = inode(&brood.join("work"));
        let now = profiles(json!({ "work": { "name": "Other", "email": "me@work" } }));
        write_changed_profiles(&env, &names(&before), &now).unwrap();
        assert_eq!(inode(&brood.join("work")), folder);
        let text = std::fs::read_to_string(brood.join("work/config")).unwrap();
        assert!(text.contains("name = \"Other\""), "{text}");
        assert!(!brood.join("play").exists());
        // A file that went astray is written anew though the settings did not change.
        std::fs::remove_file(brood.join("work/config")).unwrap();
        write_changed_profiles(&env, &names(&now), &now).unwrap();
        assert!(brood.join("work/config").is_file());
        // A name no git profile may have names no folder of one: the host's copy stays.
        std::fs::create_dir_all(brood.join("host")).unwrap();
        let odd = ["host".to_string()].into_iter().collect();
        write_changed_profiles(&env, &odd, &now).unwrap();
        assert!(brood.join("host").is_dir());
    }

    #[test]
    fn a_start_writes_the_git_profile_the_settings_hold_now_and_none_they_removed() {
        use serde_json::json;
        let home = Home::new("start-reads");
        let env = home.env();
        let set = |profiles: serde_json::Value| {
            let changes = [(crate::settings::GIT_PROFILES.to_string(), Some(profiles))];
            crate::settings::change_naming(
                &env,
                &changes,
                crate::settings::Named::Asked(Vec::new()),
            )
            .unwrap();
        };
        set(json!({ "work": { "name": "Now", "email": "me@work" } }));
        let work = Git::Profile("work".into());
        // What the plan read before the change counts not: the file is the settings' of now.
        let config = home.0.join(".config/brood/git/work/config");
        std::fs::write(&config, "stale").unwrap();
        HostCopy::of(&env).write_for(&work, "alpha").unwrap();
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.contains("\"Now\""), "{text}");
        set(json!({}));
        let error = HostCopy::of(&env)
            .write_for(&work, "alpha")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("brood rebuild alpha --git <choice>"),
            "{error}"
        );
        assert!(!config.parent().unwrap().exists());
    }
}
