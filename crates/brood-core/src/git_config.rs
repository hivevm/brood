//! The git configuration a Workspace gets: the host's or a git profile's, in a volume of the
//! Workspace's own that Brood writes through the engine before each start and mounts read-only at
//! git's system level, or none; and `gh` as git's credential helper for GitHub where the Workspace
//! gets `gh`'s login (SEC-git-config-in-a-volume). A container from before the volume keeps its
//! read-only bind of a copy under `brood/git`, which Brood writes on the host before each of its
//! starts (§17).

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use brood_devcontainer::{Definition, Mount, MountKind};

use crate::CoreError;

/// The label with the choice of git a container was created with (§12).
pub const GIT_LABEL: &str = "brood.git";

/// Where the copy of the host's configuration lies in a container (§6, §17).
pub const HOST_TARGET: &str = "/brood/git/host";

/// Where a container mounts the volume of git's configuration (§9).
const GIT_TARGET: &str = "/brood/git";

/// The value of the label `brood.helper` of the container that writes the volume, which never
/// starts (§8).
pub const WRITER: &str = "git";

/// The copies of the host's files, each with where git reads it on the host (§1). `credentials`
/// and `~/.git-credentials` are never among them.
const COPIES: [&str; 4] = ["config", "gitconfig", "ignore", "attributes"];

/// The variables by which Brood sets `gh` as git's helper for GitHub (§11).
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
/// signing key with its format; never `commit.gpgSign` or `tag.gpgSign` (§7).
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

/// Writes the file of the git profile `name` anew, by a rename, in a folder of the mode `0700`, for
/// a container from before the volume (§7, §17).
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

/// The files of the git profiles under `brood/git`, which only a container from before the volume
/// binds: writes the file of each git profile in `now` whose folder is there and whose text
/// differs, and removes the folder of each one of `before` that `now` lacks. No folder is made
/// there: a Workspace with the volume reads a change at its next start (§12, §17;
/// API-settings-file-with-program-keys §9).
pub(crate) fn write_bound_profiles(
    env: &dyn Fn(&str) -> Option<String>,
    before: &std::collections::BTreeSet<String>,
    now: &BTreeMap<String, Profile>,
) -> Result<(), CoreError> {
    let Some(git) = folder(env) else {
        return Ok(());
    };
    for (name, profile) in now.iter().filter(|(name, _)| git.join(name).is_dir()) {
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
/// (§15).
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

/// Where the git profile's file of the choice lies in a container (§7, §9).
pub const PROFILE_TARGET: &str = "/brood/git/profile";

/// The choice of git that the label of a container names; `None` where Brood made it before the
/// label. A label that is no choice is refused by its text, with `brood rm <name>`, unless a
/// rebuild names a choice (`chosen`) and so makes the container anew (§12).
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

/// The copy of the host's configuration of a container from before the volume, `brood/git/host`
/// (§17).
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
/// so that the later wins (§6).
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

/// Writes the copy of the host's configuration of a container from before the volume anew: a copy
/// of each file of clause 1 the host has, and none of one it no longer has, and the file `system`.
/// Each folder has the mode `0700` and each file `0600`, each written by a rename, so that a reader
/// sees the old file or the new one whole. No copy's content reaches an error (§8, §17).
#[cfg(test)]
pub(crate) fn write_host_copy(env: &dyn Fn(&str) -> Option<String>) -> Result<PathBuf, CoreError> {
    HostCopy::of(env).write()
}

/// The host's files that git reads as global, as the host's environment names them when a start
/// is planned, and the folder `brood/git` of a container from before the volume.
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

    /// Writes the copy of a container from before the volume anew (§17).
    pub(crate) fn write(&self) -> Result<PathBuf, CoreError> {
        write_copy(self.git.as_deref(), &self.files)
    }

    /// Writes what a start of a container from before the volume binds, with the choice `git`:
    /// the copy for `host` and for a git profile, and the git profile's file (§17).
    pub(crate) fn write_for(&self, git: &Git, workspace: &str) -> Result<(), CoreError> {
        match git {
            Git::None => Ok(()),
            Git::Host => self.write().map(|_| ()),
            Git::Profile(name) => {
                let (profile, folder) = self.profile_now(name, workspace)?;
                self.write()?;
                write_profile(folder, name, &profile)
            }
        }
    }

    /// The git profile `name` as the settings hold it now, read under their lock, so that a start
    /// never writes back what a change replaced or brings back what it removed. Where they hold it
    /// no longer, the container `workspace` is refused, naming the rebuild that makes it anew
    /// (§7, §12). Gives the folder `brood/git` beside it.
    fn profile_now(&self, name: &str, workspace: &str) -> Result<(Profile, &Path), CoreError> {
        let folder = self
            .git
            .as_deref()
            .ok_or_else(|| CoreError::Workspace("cannot read the git profile: no HOME".into()))?;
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
        let profile = profiles.get(name).cloned().ok_or_else(|| {
            CoreError::Workspace(format!(
                "the container of '{workspace}' has the git profile '{name}', which the setting \
                 git.profiles no longer holds; `brood rebuild {workspace} --git <choice>` makes \
                 it anew with a choice"
            ))
        })?;
        Ok((profile, folder))
    }

    /// The tar archive that writes the volume of a container with the choice `git` anew: the
    /// folder `host` with a copy of each file of clause 1 and `system`, and the folder `profile`
    /// with the git profile's `config`. A file the host does not have, and the `config` of a choice
    /// that names no git profile, is written empty, so that nothing written before stays. Each
    /// folder has the mode `0755`, each file `0644`, owned by root. Its entries lie under
    /// `brood/git`, where the writer mounts the volume. No copy's content reaches an error
    /// (§6, §7, §8).
    pub(crate) fn volume_archive(&self, git: &Git, workspace: &str) -> Result<Vec<u8>, CoreError> {
        let profile = match git {
            Git::Profile(name) => Some(self.profile_now(name, workspace)?.0),
            _ => None,
        };
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut copied = Vec::new();
        for name in COPIES {
            let content = match self.files.iter().find(|(n, _)| *n == name) {
                Some((_, file)) => match std::fs::metadata(file) {
                    Ok(meta) if meta.is_file() => {
                        copied.push(name);
                        std::fs::read(file).map_err(|e| {
                            CoreError::Workspace(format!(
                                "cannot copy git's configuration from {}: {e}",
                                file.display()
                            ))
                        })?
                    }
                    _ => Vec::new(),
                },
                None => Vec::new(),
            };
            files.push((format!("host/{name}"), content));
        }
        files.push(("host/system".into(), system_text(&copied).into_bytes()));
        // Empty for a choice that names no git profile: so it replaces the file of the git profile
        // a rebuild with another choice left in the volume (§7).
        let profile = profile.map(|p| profile_text(&p)).unwrap_or_default();
        files.push(("profile/config".into(), profile.into_bytes()));
        archive(&files).map_err(|e| {
            CoreError::Workspace(format!(
                "cannot write git's configuration for the volume {}: {e}",
                volume_of(workspace)
            ))
        })
    }
}

/// The tar archive of `files`, by their paths in the volume, relative to it, so that it is
/// extracted at the writer's mount of the volume and not into the writer's own layer: the volume's
/// root `./` and each folder of the mode `0755` and each file `0644`, owned by root (§8).
fn archive(files: &[(String, Vec<u8>)]) -> std::io::Result<Vec<u8>> {
    let mtime = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut builder = tar::Builder::new(Vec::new());
    let header = |kind: tar::EntryType, mode: u32, size: u64| {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(kind);
        header.set_mode(mode);
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(mtime);
        header.set_size(size);
        header
    };
    let mut folders = vec![String::new()];
    for (path, _) in files {
        if let Some((folder, _)) = path.rsplit_once('/')
            && !folders.iter().any(|f| f == folder)
        {
            folders.push(folder.to_string());
        }
    }
    for folder in folders {
        let path = match folder.as_str() {
            "" => "./".to_string(),
            folder => format!("{folder}/"),
        };
        let mut header = header(tar::EntryType::Directory, 0o755, 0);
        builder.append_data(&mut header, path, std::io::empty())?;
    }
    for (path, content) in files {
        let mut header = header(tar::EntryType::Regular, 0o644, content.len() as u64);
        builder.append_data(&mut header, path, content.as_slice())?;
    }
    builder.into_inner()
}

/// The volume of git's configuration of the Workspace `name` (§5).
pub fn volume_of(name: &str) -> String {
    format!("brood-git-{name}")
}

/// Whether `volumes` hold Brood's volume of git's configuration of the Workspace `name`: one of
/// its name with the label `brood.source`. One without the label is none of Brood's (§5, §14).
pub fn has_own_volume(volumes: &[crate::VolumeEntry], name: &str) -> bool {
    let volume = volume_of(name);
    volumes
        .iter()
        .any(|v| v.name == volume && v.labels.contains_key(crate::workspace::SOURCE_LABEL))
}

/// Refuses, before the engine pulls, builds, or creates anything, a volume of the name of the
/// Workspace `name`'s among `volumes` without the label `brood.source`, naming it. One with the
/// label is taken up, whatever source it names, since Brood writes it anew (§5).
pub(crate) fn refuse_foreign_volume(
    volumes: &[crate::VolumeEntry],
    name: &str,
) -> Result<(), CoreError> {
    let volume = volume_of(name);
    if volumes.iter().any(|v| v.name == volume) && !has_own_volume(volumes, name) {
        return Err(CoreError::Workspace(format!(
            "the volume {volume} exists without the label {}, so it is none of brood's, which \
             keeps git's configuration of '{name}' there; remove or rename that volume, or \
             --git none (git in the API) starts it without",
            crate::workspace::SOURCE_LABEL
        )));
    }
    Ok(())
}

/// Removes Brood's volume of git's configuration of the Workspace `name`, which `has_own_volume`
/// tells; one without the label stays. Gives whether one went (§13, §14).
pub async fn remove_own_volume<B: crate::Backend>(
    backend: &B,
    name: &str,
) -> Result<bool, CoreError> {
    if !has_own_volume(&backend.volumes().await?, name) {
        return Ok(false);
    }
    backend.remove_volume(&volume_of(name)).await?;
    Ok(true)
}

/// What became of the volume of git's configuration of a Workspace that was removed (§14).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VolumeGone {
    /// It had none of Brood's.
    None,
    /// The volume of this name went.
    Removed(String),
    /// The volume of this name stays, for the engine's cause.
    Stays { volume: String, why: String },
}

impl VolumeGone {
    /// The line that says it, where there is one to say.
    pub fn said(&self) -> Option<String> {
        match self {
            Self::None => None,
            Self::Removed(volume) => Some(format!(
                "removed its volume of git's configuration {volume}"
            )),
            Self::Stays { volume, why } => Some(format!(
                "its volume of git's configuration {volume} stays: {why}; `docker volume rm \
                 {volume}` removes it"
            )),
        }
    }
}

/// Removes Brood's volume of git's configuration of the Workspace `name` once its container is
/// gone, without a question. A fault leaves it and says so, and stops nothing else of the
/// removal (§14).
pub async fn remove_after_workspace<B: crate::Backend>(backend: &B, name: &str) -> VolumeGone {
    match remove_own_volume(backend, name).await {
        Ok(false) => VolumeGone::None,
        Ok(true) => VolumeGone::Removed(volume_of(name)),
        Err(e) => VolumeGone::Stays {
            volume: volume_of(name),
            why: e.to_string(),
        },
    }
}

/// The mount of the volume of the Workspace `name`, read-only at `/brood/git` (§9, §16).
pub(crate) fn mount_of(name: &str) -> Mount {
    Mount {
        kind: MountKind::Volume,
        source: Some(volume_of(name)),
        target: GIT_TARGET.into(),
        read_only: true,
        subpath: None,
        tmpfs: Default::default(),
    }
}

/// The fault of a write of the volume of the Workspace `name`: the volume and the engine's cause,
/// never a copy's content (§8).
fn write_failed(name: &str, e: CoreError) -> CoreError {
    CoreError::Workspace(format!(
        "cannot write git's configuration into the volume {}: {e}",
        volume_of(name)
    ))
}

/// Pulls the image of the container that writes the volume of the Workspace `name`, unless the
/// engine holds it: before anything is replaced, so that a rebuild that cannot write keeps its old
/// container (§8).
pub(crate) async fn pull_writer<B: crate::Backend>(
    backend: &B,
    name: &str,
) -> Result<(), CoreError> {
    backend
        .pull(crate::git::HELPER_IMAGE)
        .await
        .map_err(|e| write_failed(name, e))
}

/// Writes `archive` into the volume of the Workspace `name` through the engine, once
/// [`pull_writer`] pulled its image: by the archive upload at the mount of the volume, into a
/// container of the helper's image that mounts the volume writable and nothing of the host, which
/// is created, never started, and removed. The engine resolves the upload into the volume, also
/// where the container does not run. A fault names the volume and the engine's cause, never a
/// copy's content (§8).
pub(crate) async fn write_volume<B: crate::Backend>(
    backend: &B,
    name: &str,
    archive: Vec<u8>,
) -> Result<(), CoreError> {
    let failed = |e: CoreError| write_failed(name, e);
    let spec = crate::ContainerSpec {
        image: crate::git::HELPER_IMAGE.into(),
        labels: HashMap::from([(crate::git::HELPER_LABEL.to_string(), WRITER.to_string())]),
        env: Vec::new(),
        user: None,
        working_dir: "/".into(),
        entrypoint: vec!["true".into()],
        mounts: vec![Mount {
            read_only: false,
            ..mount_of(name)
        }],
        userns: None,
        run_args: Default::default(),
        devices: Vec::new(),
        group_add: Vec::new(),
        security_opt: Vec::new(),
    };
    let writer = backend.create(spec).await.map_err(failed)?;
    let written = backend.upload(&writer, GIT_TARGET, archive).await;
    let _ = backend.remove(&writer).await;
    written.map_err(failed)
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

/// Whether a variable named `name` is one of git's that Brood sets for GitHub's helper (§11).
fn is_helper_variable(name: &str) -> bool {
    name == "GIT_CONFIG_COUNT"
        || ["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

/// The variables of git that a new container gets; its mount is the volume of its name
/// (§9, §11).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Given {
    pub env: Vec<(String, String)>,
}

/// What a Workspace of `definition` gets of git by `git`, and with `gh` where it gets `gh`'s login:
/// the variables. Refuses, before the engine, a Definition that sets what Brood sets, or mounts at,
/// in, or around `/brood/git` (§9, §10, §11).
pub(crate) fn apply(
    definition: &Definition,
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
                "{file}: a mount at {} lies at, in, or around {GIT_TARGET}, where brood mounts \
                 git's configuration; --git none (git in the API) starts it without",
                mount.target
            )));
        }
        let system = match git {
            Git::Profile(_) => format!("{PROFILE_TARGET}/config"),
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
    Ok(Given { env: variables })
}

/// The variables that set `gh` as git's only credential helper for GitHub: for each URL, an empty
/// helper that drops those before it, then `gh`'s (§11).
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
    //! Verifies: SEC-git-config-in-a-volume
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
    fn the_copy_from_before_the_volume_holds_the_four_files_and_drops_one_the_host_removed() {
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

    /// The entries of `archive`, by path: each one's mode, owner, and text.
    fn entries(archive: &[u8]) -> BTreeMap<String, (u32, u64, String)> {
        let mut held = BTreeMap::new();
        for entry in tar::Archive::new(archive).entries().unwrap() {
            let mut entry = entry.unwrap();
            let path = entry.path().unwrap().display().to_string();
            let header = entry.header();
            let (mode, uid) = (header.mode().unwrap(), header.uid().unwrap());
            let mut text = String::new();
            std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
            held.insert(path, (mode, uid, text));
        }
        held
    }

    #[test]
    fn the_volume_holds_the_copies_that_exist_system_and_the_profile_each_readable_by_all() {
        use serde_json::json;
        let home = Home::new("volume");
        let env = home.env();
        let git = home.0.join(".config/git");
        std::fs::write(git.join("config"), "[user]\n\tname = Host\n").unwrap();
        std::fs::write(home.0.join(".gitconfig"), "[core]\n\teditor = vi\n").unwrap();
        std::fs::write(git.join("ignore"), "*.log\n").unwrap();
        std::fs::write(git.join("attributes"), "*.png binary\n").unwrap();
        std::fs::write(git.join("credentials"), "https://u:secret@github.com\n").unwrap();
        std::fs::write(home.0.join(".git-credentials"), "https://u:secret@x\n").unwrap();
        let held = entries(
            &HostCopy::of(&env)
                .volume_archive(&Git::Host, "alpha")
                .unwrap(),
        );
        let paths: Vec<&str> = held.keys().map(String::as_str).collect();
        assert_eq!(
            paths,
            [
                "./",
                "host/",
                "host/attributes",
                "host/config",
                "host/gitconfig",
                "host/ignore",
                "host/system",
                "profile/",
                "profile/config",
            ]
        );
        // Each folder 0755 and each file 0644, owned by root, so each user of the container reads
        // them and none but root writes them (§8).
        for (path, (mode, uid, _)) in &held {
            let wanted = if path.ends_with('/') { 0o755 } else { 0o644 };
            assert_eq!((*mode, *uid), (wanted, 0), "{path}");
        }
        assert_eq!(held["host/config"].2, "[user]\n\tname = Host\n");
        assert_eq!(held["host/gitconfig"].2, "[core]\n\teditor = vi\n");
        assert!(held.values().all(|(_, _, text)| !text.contains("secret")));
        let system = &held["host/system"].2;
        assert_eq!(system, &system_text(&COPIES));
        // The choice `host` names no git profile: its file is empty.
        assert_eq!(held["profile/config"].2, "");
        // What the host removed is written empty, and `system` no longer names it.
        std::fs::remove_file(git.join("ignore")).unwrap();
        std::fs::remove_file(home.0.join(".gitconfig")).unwrap();
        let held = entries(
            &HostCopy::of(&env)
                .volume_archive(&Git::Host, "alpha")
                .unwrap(),
        );
        assert_eq!(held["host/ignore"].2, "");
        assert_eq!(held["host/gitconfig"].2, "");
        assert!(!held["host/system"].2.contains("excludesFile"));
        // A git profile's file, from the settings as they are now; no other git profile's.
        let changes = [(
            crate::settings::GIT_PROFILES.to_string(),
            Some(json!({
                "work": { "name": "Me", "email": "me@work" },
                "play": { "name": "Me", "email": "me@play" },
            })),
        )];
        crate::settings::change(&env, &changes).unwrap();
        let work = Git::Profile("work".into());
        let held = entries(&HostCopy::of(&env).volume_archive(&work, "alpha").unwrap());
        let profile = &held["profile/config"].2;
        assert_eq!(
            profile,
            &profile_text(&Profile {
                name: "Me".into(),
                email: "me@work".into(),
                signing_key: None
            })
        );
        assert!(held.values().all(|(_, _, text)| !text.contains("me@play")));
        // No folder under brood/git on the host for it (§17).
        assert!(!home.0.join(".config/brood/git").exists());
        // The host's own files are as they were.
        assert_eq!(
            std::fs::read_to_string(git.join("config")).unwrap(),
            "[user]\n\tname = Host\n"
        );
    }

    #[test]
    fn only_a_volume_with_the_label_is_broods_and_one_without_is_refused_by_name() {
        let volume = |labels: HashMap<String, String>| crate::VolumeEntry {
            name: "brood-git-alpha".into(),
            labels,
            ..Default::default()
        };
        let own = volume(crate::claude_data::volume_labels("/src/other"));
        assert!(has_own_volume(std::slice::from_ref(&own), "alpha"));
        // One of another source is taken up, since Brood writes it anew (§5).
        refuse_foreign_volume(&[own], "alpha").unwrap();
        refuse_foreign_volume(&[], "alpha").unwrap();
        let foreign = volume(HashMap::new());
        assert!(!has_own_volume(std::slice::from_ref(&foreign), "alpha"));
        let error = refuse_foreign_volume(&[foreign], "alpha")
            .unwrap_err()
            .to_string();
        for said in ["brood-git-alpha", "brood.source", "--git none"] {
            assert!(error.contains(said), "{said}: {error}");
        }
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
    fn host_names_its_system_file_in_the_volume_mounted_read_only_and_none_adds_nothing() {
        let Given { env: variables } =
            apply(&definition(&[], &[]), (&Git::Host, &BTreeMap::new()), false).unwrap();
        assert_eq!(
            variables,
            [(
                "GIT_CONFIG_SYSTEM".to_string(),
                "/brood/git/host/system".to_string()
            )]
        );
        assert!(variables.iter().all(|(n, _)| n != "GIT_CONFIG_GLOBAL"));
        // The Workspace's own volume, read-only at /brood/git, and no host path.
        let mount = mount_of("alpha");
        assert_eq!(mount.kind, MountKind::Volume);
        assert_eq!(mount.source.as_deref(), Some("brood-git-alpha"));
        assert_eq!(mount.target, "/brood/git");
        assert!(mount.read_only);
        assert!(crate::host_path(&mount).is_none());
        let Given { env: variables } =
            apply(&definition(&[], &[]), (&Git::None, &BTreeMap::new()), false).unwrap();
        assert!(variables.is_empty());
    }

    #[test]
    fn a_definition_that_sets_what_brood_sets_or_mounts_at_brood_git_is_refused_for_host() {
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
            let error = apply(&d, (&Git::Host, &BTreeMap::new()), false)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains(says) && error.contains("--git none"),
                "{error}"
            );
            assert!(
                apply(&d, (&Git::None, &BTreeMap::new()), false).is_ok(),
                "{says}"
            );
        }
        // A remoteEnv counts as well, and a mount beside it passes.
        let mut d = definition(&[], &["/brood/gitx", "/data"]);
        assert!(apply(&d, (&Git::Host, &BTreeMap::new()), false).is_ok());
        d.remote_env
            .insert("GIT_CONFIG_SYSTEM".into(), Some("/x".into()));
        assert!(apply(&d, (&Git::Host, &BTreeMap::new()), false).is_err());
    }

    #[test]
    fn ghs_login_sets_gh_as_gits_only_helper_for_github_for_each_choice() {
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
                apply(&definition(&[], &[]), (&git, &BTreeMap::new()), true).unwrap();
            let helper: Vec<_> = variables
                .into_iter()
                .filter(|(n, _)| is_helper_variable(n))
                .collect();
            assert_eq!(helper, expected, "{git}");
            let Given { env: without, .. } =
                apply(&definition(&[], &[]), (&git, &BTreeMap::new()), false).unwrap();
            assert!(without.iter().all(|(n, _)| !is_helper_variable(n)), "{git}");
        }
        // A Definition that sets one of them is refused where Brood sets them, and starts without.
        for name in ["GIT_CONFIG_COUNT", "GIT_CONFIG_KEY_0", "GIT_CONFIG_VALUE_7"] {
            let d = definition(&[(name, "x")], &[]);
            let error = apply(&d, (&Git::None, &BTreeMap::new()), true)
                .unwrap_err()
                .to_string();
            assert!(error.contains(name), "{error}");
            assert!(apply(&d, (&Git::None, &BTreeMap::new()), false).is_ok());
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
    fn a_profile_names_its_config_in_the_volume_and_a_name_of_none_is_refused() {
        use serde_json::json;
        let known = profiles(json!({
            "work": { "name": "Me", "email": "me@work" },
            "play": { "name": "Me", "email": "me@play" },
        }));
        let work = Git::Profile("work".into());
        let Given { env: variables } =
            apply(&definition(&[], &[]), (&work, &known), false).unwrap();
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
        assert!(apply(&d, (&work, &known), false).is_err());
    }

    #[test]
    fn a_change_writes_only_a_bound_profile_and_removes_a_removed_ones_folder() {
        use serde_json::json;
        let home = Home::new("changed");
        let env = home.env();
        let brood = home.0.join(".config/brood/git");
        let before = profiles(json!({
            "work": { "name": "Me", "email": "me@work" },
            "play": { "name": "Me", "email": "me@play" },
        }));
        let names = |p: &BTreeMap<String, Profile>| p.keys().cloned().collect();
        // No folder under brood/git is made for a git profile: a Workspace reads it from its
        // volume at its next start (§12, §17).
        write_bound_profiles(&env, &Default::default(), &before).unwrap();
        assert!(!brood.exists());
        // The folder a container from before bound goes with its git profile.
        for name in ["work", "play"] {
            write_profile(&brood, name, &before[name]).unwrap();
        }
        // A container from before sees the change in the same folder, by a rename.
        let inode = |p: &Path| std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(p).unwrap());
        let folder = inode(&brood.join("work"));
        let now = profiles(json!({ "work": { "name": "Other", "email": "me@work" } }));
        write_bound_profiles(&env, &names(&before), &now).unwrap();
        assert!(!brood.join("play").exists());
        assert_eq!(inode(&brood.join("work")), folder);
        let text = std::fs::read_to_string(brood.join("work/config")).unwrap();
        assert!(text.contains("name = \"Other\""), "{text}");
        // A file that went astray in a bound folder is written anew though the settings did not
        // change.
        std::fs::remove_file(brood.join("work/config")).unwrap();
        write_bound_profiles(&env, &names(&now), &now).unwrap();
        assert!(brood.join("work/config").is_file());
        // A name no git profile may have names no folder of one: the host's copy stays.
        std::fs::create_dir_all(brood.join("host")).unwrap();
        let odd = ["host".to_string()].into_iter().collect();
        write_bound_profiles(&env, &odd, &now).unwrap();
        assert!(brood.join("host").is_dir());
    }

    #[test]
    fn a_start_from_before_the_volume_writes_the_git_profile_the_settings_hold_now() {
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
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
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
