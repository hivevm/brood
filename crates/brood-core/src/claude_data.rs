//! Claude Code's data of each Workspace: the host's folder as the shared base, a folder of the
//! Workspace's own at each place of each use, and the user's settings read-only over the base
//! (OPS-claude-data-kept-per-workspace).

use std::path::{Path, PathBuf};

use brood_devcontainer::{Definition, Mount, MountKind};

use crate::CoreError;
use crate::claude::{Login, candidate_folders, resolved};

/// The label that names a container's folder of Claude Code's data (§2).
pub const DATA_LABEL: &str = "brood.claudeData";
/// Where the host's `plugins/` lies, read-only, as Claude Code's seed of plugins (§6).
pub const SEED_TARGET: &str = "/brood/claude-plugins";
/// The variable that names the seed to Claude Code (§6).
pub const SEED_VARIABLE: &str = "CLAUDE_CODE_PLUGIN_SEED_DIR";
/// The end of the record's name beside a Workspace's folder (§3).
const RECORD: &str = ".brood-source";

/// The places of each use, each bound from a subfolder of the Workspace's own (§5).
pub const PLACES: &[&str] = &[
    "projects",
    "file-history",
    "sessions",
    "session-env",
    "shell-snapshots",
    "plans",
    "tasks",
    "todos",
    "debug",
    "paste-cache",
    "image-cache",
    "uploads",
    "downloads",
    "dev-mods",
    "cache",
    "backups",
    "telemetry",
    "statsig",
    "ide",
    "agent-memory",
    "jobs",
    "daemon",
    "usage-data",
    "feedback",
    "feedback-bundles",
    "seed-admin",
    "plugins",
    "rm-guard",
    "state",
];

/// The entries that stay shared and writable in the base, beside each whose name ends in `.lock`
/// (§7). The stamp of `policy-limits.json` is listed by both of the names it may have.
pub const SHARED: &[&str] = &[
    ".credentials.json",
    ".claude.json",
    "history.jsonl",
    ".config.json",
    "stats-cache.json",
    ".last-cleanup",
    ".last-update-result.json",
    "mcp-needs-auth-cache.json",
    "mcp-event-cursors.json",
    "remote-settings.json",
    "remote-settings-consent.json",
    "policy-limits.json",
    "policy-limits.stamp.json",
    "policy-limits.json.stamp.json",
];

/// The user's settings files that Brood creates where the host lacks them, with what they hold:
/// Claude Code warns of a `keybindings.json` without its `bindings` array (§6).
pub const SETTINGS_FILES: &[(&str, &str)] = &[
    ("settings.json", "{}"),
    ("CLAUDE.md", ""),
    ("keybindings.json", r#"{"bindings": []}"#),
];

/// The user's settings folders that Brood creates where the host lacks them (§6).
pub const SETTINGS_FOLDERS: &[&str] = &[
    "rules",
    "skills",
    "agents",
    "commands",
    "output-styles",
    "workflows",
    "themes",
];

/// Whether the top-level entry `name` stays shared and writable in the base (§7).
pub(crate) fn is_shared(name: &str) -> bool {
    SHARED.contains(&name) || name.ends_with(".lock")
}

/// Whether Brood knows the top-level entry `name`: a place, a shared entry, or a setting it
/// creates. Every other one is named in `claude-data-shared` (§6).
fn is_known(name: &str) -> bool {
    PLACES.contains(&name)
        || is_shared(name)
        || SETTINGS_FILES.iter().any(|(f, _)| *f == name)
        || SETTINGS_FOLDERS.contains(&name)
}

/// The data folder where `claude.dataFolder` is unset: `brood/claude` under `$XDG_DATA_HOME`, else
/// under `~/.local/share` (§1). `None` where the host names neither.
pub fn default_folder(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let absolute = |name: &str| env(name).filter(|v| v.starts_with('/')).map(PathBuf::from);
    let data = absolute("XDG_DATA_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".local/share")))?;
    Some(data.join("brood").join("claude"))
}

/// Why `folder` may not be the data folder, or `None` where it may (§1): it is no absolute path,
/// it is the home or holds it, or it is, lies in, or holds the host's folder of Claude Code or of
/// `gh`, or a folder `brood` of the host user's configuration, cache, or state.
pub fn refused_folder(folder: &Path, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    if !folder.is_absolute() {
        return Some("it takes an absolute folder of the host".into());
    }
    let folder = resolved(folder);
    let overlap = |other: &Path| crate::home::overlap(&folder, &resolved(other));
    if let Some(home) = env("HOME").filter(|h| !h.is_empty())
        && resolved(Path::new(&home)).starts_with(&folder)
    {
        return Some(format!("it is the home ({home}) or holds it"));
    }
    for login in Login::ALL {
        if let Some(host) = candidate_folders(login, env).iter().find(|f| overlap(f)) {
            return Some(format!(
                "it meets the host's folder of {} ({})",
                login.name(),
                host.display()
            ));
        }
    }
    crate::home::brood_folders_but_data(env)
        .into_iter()
        .find(|f| overlap(f))
        .map(|f| format!("it meets brood's own folder ({})", f.display()))
}

/// The data folder of a start: `claude.dataFolder`, else its default, or why there is none
/// (§1).
pub fn folder_of(
    setting: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<PathBuf, CoreError> {
    let folder = match setting {
        Some(folder) => folder.to_path_buf(),
        None => default_folder(env).ok_or_else(|| {
            CoreError::Workspace(
                "brood finds no folder for Claude Code's data: neither XDG_DATA_HOME nor HOME is \
                 set; set claude.dataFolder to one"
                    .into(),
            )
        })?,
    };
    match refused_folder(&folder, env) {
        Some(why) => Err(CoreError::Workspace(format!(
            "claude.dataFolder cannot be {}: {why}; `brood settings --unset claude.dataFolder` \
             takes it back",
            folder.display()
        ))),
        None => Ok(folder),
    }
}

/// `source` as its record names it: a Git URL without its user and password, a token given as
/// the user included (§3).
pub fn recorded(source: &str) -> String {
    crate::clones::without_user(source)
}

/// What a Workspace that gets Claude Code's login needs of its data, known where its start is
/// planned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Data {
    /// The data folder, which holds the folder of each Workspace (§1).
    pub folder: PathBuf,
    /// The host's Claude Code folder, the base, where the Workspace gets the login (§4); `None`
    /// where it is withheld (§8).
    pub host: Option<PathBuf>,
    /// Where the base lies in the container (§2).
    pub target: String,
}

impl Data {
    /// The folder of the Workspace `name` (§2).
    pub fn of(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    /// The record beside the folder of the Workspace `name` (§3).
    fn record(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}{RECORD}"))
    }

    /// Refuses, before any call to the engine, a folder of `name` that exists and whose record
    /// names another source than `source`, or none; gives the sentence of `claude-data-kept`
    /// where it names the same (§3).
    pub fn take_up(&self, name: &str, source: &str) -> Result<Option<String>, CoreError> {
        // A Workspace's folder never lies where another's record does.
        if name.ends_with(RECORD) {
            return Err(CoreError::Workspace(format!(
                "a Workspace's name may not end in {RECORD}, which names the records of Claude \
                 Code's data; rename '{name}'"
            )));
        }
        let folder = self.of(name);
        if std::fs::symlink_metadata(&folder).is_err() {
            return Ok(None);
        }
        let source = recorded(source);
        let recorded = std::fs::read_to_string(self.record(name)).ok();
        if recorded.as_deref().map(str::trim_end) == Some(source.as_str()) {
            // A folder whose Workspace never ran, as where a pull failed, holds nothing to name.
            let holds = PLACES
                .iter()
                .any(|p| std::fs::read_dir(folder.join(p)).is_ok_and(|mut e| e.next().is_some()));
            if !holds {
                return Ok(None);
            }
            return Ok(Some(format!(
                "Claude Code's data of {source}, kept in {} by this Workspace's name, which the \
                 new container gets again",
                folder.display()
            )));
        }
        let other = recorded.map_or("no record of its source".into(), |r| {
            format!("the source {}", r.trim_end())
        });
        Err(CoreError::Workspace(format!(
            "the folder of Claude Code's data {} holds {other}, and this Workspace's source is \
             {source}; `brood claude-data rm {name}` removes it, or start the source under another \
             name",
            folder.display()
        )))
    }

    /// Lays the data of the Workspace `name` of `source` out for a new container (§2 to §8): it
    /// creates the Workspace's folder with its record, and gives what the container binds of it.
    /// With the login, it reads the names of the host's top-level entries, refuses a symbolic link
    /// among them, creates what is missing on the host, and gives the mounts over the base, the
    /// seed's variable, and the entries it does not know. Without it, it gives the Workspace's
    /// volume alone at the target, and nothing of the host's folder (§8).
    pub fn lay_out(&self, name: &str, source: &str) -> Result<Layout, CoreError> {
        let entries = match &self.host {
            Some(host) => Some(base_entries(host)?),
            None => None,
        };
        // The record first, so that no folder of a Workspace lies there without one (§3).
        crate::claude::create_missing(std::slice::from_ref(&self.folder))?;
        std::fs::write(self.record(name), format!("{}\n", recorded(source)))
            .map_err(CoreError::Io)?;
        let own = self.of(name);
        crate::claude::create_missing(std::slice::from_ref(&own))?;
        let mut layout = Layout {
            folder: own.clone(),
            ..Layout::default()
        };
        let (Some(host), Some(entries)) = (&self.host, entries) else {
            // Withheld: a volume of its own, no host path, and no place of each use (§8).
            let volume = volume_of(name);
            layout.mounts.push(Mount {
                kind: MountKind::Volume,
                source: Some(volume.clone()),
                target: self.target.clone(),
                read_only: false,
                subpath: None,
                tmpfs: Default::default(),
            });
            layout.volume = Some((volume, self.target.clone()));
            return Ok(layout);
        };
        let places: Vec<PathBuf> = PLACES.iter().map(|p| own.join(p)).collect();
        crate::claude::create_missing(&places)?;
        let at = |entry: &str| format!("{}/{entry}", self.target.trim_end_matches('/'));
        for place in PLACES {
            layout.mounts.push(bind(&own.join(place), at(place), false));
        }
        for entry in &entries {
            if PLACES.contains(&entry.as_str()) || is_shared(entry) {
                continue;
            }
            let source = host.join(entry);
            layout.mounts.push(bind(&source, at(entry), true));
            layout.read_only.push(source);
            if !is_known(entry) {
                layout.unknown.push(entry.clone());
            }
        }
        let plugins = host.join("plugins");
        layout
            .mounts
            .push(bind(&plugins, SEED_TARGET.to_string(), true));
        layout.read_only.push(plugins);
        layout
            .env
            .push((SEED_VARIABLE.to_string(), SEED_TARGET.to_string()));
        Ok(layout)
    }
}

/// The volume that holds the data of the Workspace `name` without Claude Code's login (§8).
pub fn volume_of(name: &str) -> String {
    format!("brood-claude-{name}")
}

/// The labels Brood creates the volume of §8 with: its source, as the record names it (§3).
pub fn volume_labels(source: &str) -> std::collections::HashMap<String, String> {
    let label = crate::workspace::SOURCE_LABEL.to_string();
    std::collections::HashMap::from([(label, recorded(source))])
}

/// Whether `volumes` hold Brood's volume of §8 of the Workspace `name`: one of its name with the
/// label of its source. One without the label is none of Brood's, and stays (§3, §11).
pub fn has_own_volume(volumes: &[crate::VolumeEntry], name: &str) -> bool {
    let volume = volume_of(name);
    volumes
        .iter()
        .any(|v| v.name == volume && volume_source(v).is_some())
}

/// Removes Brood's volume of §8 of the Workspace `name`, which `has_own_volume` tells; one without
/// the label is none of Brood's, and stays. Gives whether one went (§10, §11).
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

/// The source the label of `volume` names, where it has one (§3, §8).
fn volume_source(volume: &crate::VolumeEntry) -> Option<&str> {
    let source = volume.labels.get(crate::workspace::SOURCE_LABEL)?;
    Some(source.as_str())
}

/// Refuses, before the engine pulls, builds, or creates anything, a volume of §8 of `name` among
/// `volumes` whose label names another source than `source`, or none; gives the sentence of
/// `claude-data-kept` where it names the same (§3, §8).
pub fn take_up_volume(
    volumes: &[crate::VolumeEntry],
    name: &str,
    source: &str,
) -> Result<Option<String>, CoreError> {
    let volume = volume_of(name);
    let Some(found) = volumes.iter().find(|v| v.name == volume) else {
        return Ok(None);
    };
    let source = recorded(source);
    match volume_source(found) {
        Some(labelled) if labelled == source => Ok(Some(format!(
            "Claude Code's data of {source}, kept in the volume {volume} by this Workspace's \
             name, which the new container gets again"
        ))),
        labelled => {
            let other = labelled.map_or("no label of its source".into(), |l| {
                format!("the source {l}")
            });
            Err(CoreError::Workspace(format!(
                "the volume of Claude Code's data {volume} holds {other}, and this Workspace's \
                 source is {source}; `brood claude-data rm {name}` removes it where no Workspace \
                 of that name exists, the engine's `volume rm {volume}` otherwise, or start the \
                 source under another name"
            )))
        }
    }
}

/// The names of the top-level entries of the host's folder `host`, made first where it is
/// missing, with what the host lacks of the places and the settings; a symbolic link among them is
/// refused (§5, §6).
fn base_entries(host: &Path) -> Result<Vec<String>, CoreError> {
    crate::claude::create_missing(&[host.to_path_buf()])?;
    let mut entries = names(host)?;
    if let Some(link) = entries.iter().find(|(_, link)| *link) {
        return Err(CoreError::Workspace(format!(
            "the entry {} of the host's Claude Code folder {} is a symbolic link, which brood \
             binds into no Workspace, wherever it leads; put the file or folder itself there",
            link.0,
            host.display()
        )));
    }
    make_missing(host)?;
    for made in PLACES
        .iter()
        .chain(SETTINGS_FOLDERS)
        .chain(SETTINGS_FILES.iter().map(|(f, _)| f))
    {
        if !entries.iter().any(|(n, _)| n == made) {
            entries.push(((*made).to_string(), false));
        }
    }
    let mut entries: Vec<String> = entries.into_iter().map(|(n, _)| n).collect();
    entries.sort();
    Ok(entries)
}

/// The names of the top-level entries of the host's folder `host`, each with whether it is a
/// symbolic link. Nothing else of them is read (§6; SEC-logins-given-from-host §10).
fn names(host: &Path) -> Result<Vec<(String, bool)>, CoreError> {
    let unreadable = |e: std::io::Error| {
        CoreError::Workspace(format!(
            "brood cannot read the names in the host's Claude Code folder {}: {e}",
            host.display()
        ))
    };
    let mut names = Vec::new();
    for entry in std::fs::read_dir(host).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let link = entry.file_type().map_err(unreadable)?.is_symlink();
        names.push((entry.file_name().to_string_lossy().into_owned(), link));
    }
    Ok(names)
}

/// Creates in the host's folder `host` each place, settings folder, and settings file that is
/// missing, so that the engine creates none (§5, §6).
fn make_missing(host: &Path) -> Result<(), CoreError> {
    let folders: Vec<PathBuf> = PLACES
        .iter()
        .chain(SETTINGS_FOLDERS)
        .map(|f| host.join(f))
        .filter(|f| std::fs::symlink_metadata(f).is_err())
        .collect();
    crate::claude::create_missing(&folders)?;
    for (file, content) in SETTINGS_FILES {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(host.join(file));
        match made {
            Ok(mut made) => made.write_all(content.as_bytes()).map_err(CoreError::Io)?,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(CoreError::Io(e)),
        }
    }
    Ok(())
}

/// What a new container gets of Claude Code's data beside the base.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// The Workspace's folder (§2).
    pub folder: PathBuf,
    /// The mounts over the base, and the seed (§5, §6); or the Workspace's volume alone (§8).
    pub mounts: Vec<Mount>,
    /// The seed's variable (§6).
    pub env: Vec<(String, String)>,
    /// The host's entries bound read-only, which must still be there at the engine's create (§6).
    pub read_only: Vec<PathBuf>,
    /// The top-level entries Brood does not know, bound read-only (§6).
    pub unknown: Vec<String>,
    /// The Workspace's volume and its target, where the login is withheld (§8).
    pub volume: Option<(String, String)>,
}

impl Layout {
    /// The sentence of the phase `claude-data` (§13).
    pub fn said(&self) -> String {
        match &self.volume {
            None => format!(
                "Claude Code keeps this Workspace's data in {}; the login, the base, and the \
                 settings come from the host, the settings read-only",
                self.folder.display()
            ),
            Some((volume, _)) => format!(
                "Claude Code keeps this Workspace's data and configuration in the volume \
                 {volume}; neither the login, nor the base, nor the settings come from the host"
            ),
        }
    }

    /// The sentence of the phase `claude-data-shared`, where an entry is unknown (§6).
    pub fn shared(&self) -> Option<String> {
        (!self.unknown.is_empty()).then(|| {
            format!(
                "entries of the host's Claude Code folder that brood does not know, which this \
                 Workspace reads read-only: {}",
                self.unknown.join(", ")
            )
        })
    }
}

/// Makes again, for a start of a container with the login whose own folder of data is `own`, what
/// its binds need and that folder or the host's folder `host` lost since: the engine binds no
/// missing source (§5, §6). A container without the login binds neither (§8).
pub fn remake(host: &Path, own: &Path) -> Result<(), CoreError> {
    crate::claude::create_missing(&[host.to_path_buf()])?;
    make_missing(host)?;
    let places: Vec<PathBuf> = PLACES.iter().map(|p| own.join(p)).collect();
    crate::claude::create_missing(&places)
}

/// A folder of Claude Code's data in the data folder, as `brood claude-data ls` lists it (§11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The name of its Workspace, which is the folder's name.
    pub name: String,
    /// The folder; `None` for a volume whose folder is gone.
    pub folder: Option<PathBuf>,
    /// The source its record names, or its volume's label where it has no folder; `None` without
    /// either.
    pub source: Option<String>,
    /// Its volume of §8, where the engine has one.
    pub volume: Option<String>,
    /// The Workspace whose container's label names it; `None` where it is gone.
    pub workspace: Option<String>,
    /// Its size in bytes, where it was asked for.
    pub size: Option<u64>,
}

/// The Workspace of `workspaces` whose label names `folder` (§2).
fn workspace_of<'a>(
    folder: &Path,
    workspaces: &'a [crate::workspace::Workspace],
) -> Option<&'a crate::workspace::Workspace> {
    let folder = resolved(folder);
    workspaces.iter().find(|w| {
        let label = w.claude_data.as_deref().filter(|l| !l.is_empty());
        label.is_some_and(|l| resolved(Path::new(l)) == folder)
    })
}

/// The name of the Workspace of `workspaces` that has the folder `name` of the data folder `data`,
/// or, where that folder is gone, the volume of §8 of that name.
pub fn held_by(
    data: &Path,
    name: &str,
    workspaces: &[crate::workspace::Workspace],
) -> Option<String> {
    let folder = data.join(name);
    let held = match std::fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) {
        true => workspace_of(&folder, workspaces),
        false => workspaces.iter().find(|w| w.name == name),
    };
    held.map(|w| w.name.clone())
}

/// Each folder in the data folder `data`, and each volume of §8 among the engine's `volumes` without
/// one, with its source, its Workspace among `workspaces`, and, where `sizes` gives the engine's
/// sizes of its volumes, its size: the folder's, measured without following a symbolic link, and
/// its volume's (§11).
pub fn list(
    data: &Path,
    workspaces: &[crate::workspace::Workspace],
    volumes: &[crate::VolumeEntry],
    sizes: Option<&std::collections::HashMap<String, i64>>,
) -> Result<Vec<Kept>, CoreError> {
    let entries = match std::fs::read_dir(data) {
        Ok(entries) => entries
            .collect::<Result<Vec<_>, _>>()
            .map_err(CoreError::Io)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(CoreError::Io(e)),
    };
    let has_volume = |name: &str| has_own_volume(volumes, name);
    let volume_size = |name: &str| {
        let size = sizes.and_then(|s| s.get(&volume_of(name)).copied());
        u64::try_from(size.unwrap_or(0)).unwrap_or(0)
    };
    let mut kept = Vec::new();
    for entry in entries {
        if !entry.file_type().map_err(CoreError::Io)?.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let folder = entry.path();
        let record = data.join(format!("{name}{RECORD}"));
        kept.push(Kept {
            source: std::fs::read_to_string(record)
                .ok()
                .map(|r| r.trim_end().to_string()),
            workspace: workspace_of(&folder, workspaces).map(|w| w.name.clone()),
            size: sizes.map(|_| measured(&folder) + volume_size(&name)),
            volume: has_volume(&name).then(|| volume_of(&name)),
            name,
            folder: Some(folder),
        });
    }
    // A volume whose folder is gone, as where `claude.dataFolder` moved, is listed by its label;
    // one without the label is none of Brood's.
    for volume in volumes {
        let Some(name) = volume.name.strip_prefix("brood-claude-") else {
            continue;
        };
        let Some(source) = volume_source(volume) else {
            continue;
        };
        if name.is_empty() || kept.iter().any(|k| k.name == name) {
            continue;
        }
        kept.push(Kept {
            name: name.to_string(),
            source: Some(source.to_string()),
            workspace: workspaces
                .iter()
                .find(|w| w.name == name)
                .map(|w| w.name.clone()),
            size: sizes.map(|_| volume_size(name)),
            volume: Some(volume.name.clone()),
            folder: None,
        });
    }
    kept.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(kept)
}

/// The bytes of the files in `folder`, its subfolders included, following no symbolic link; what
/// cannot be read counts nothing (§11).
fn measured(folder: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => measured(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// Removes the folder `name` of the data folder `data` and its record, where no Workspace of
/// `workspaces` has it (§3, §11). `has_volume` says the engine has its volume of §8, which the
/// caller removes; a name without a folder is refused only without one. Gives the folder, where
/// there was one.
pub fn remove_kept(
    data: &Path,
    name: &str,
    workspaces: &[crate::workspace::Workspace],
    has_volume: bool,
) -> Result<Option<PathBuf>, CoreError> {
    let plain = !name.is_empty() && name != "." && name != ".." && !name.contains('/');
    if !plain || name.ends_with(RECORD) {
        return Err(CoreError::Workspace(format!(
            "'{name}' names no folder of Claude Code's data"
        )));
    }
    let folder = data.join(name);
    let is_folder = std::fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir());
    if !is_folder && let Some(workspace) = held_by(data, name, workspaces) {
        return Err(CoreError::Workspace(format!(
            "the volume {} is Workspace '{workspace}''s, which exists; `brood rm {workspace} \
             --claude-data remove` removes both",
            volume_of(name)
        )));
    }
    if !is_folder && has_volume {
        return Ok(None);
    }
    if !is_folder {
        return Err(CoreError::Workspace(format!(
            "{} holds no folder of Claude Code's data named '{name}'; `brood claude-data ls` lists \
             them",
            data.display()
        )));
    }
    if let Some(workspace) = workspace_of(&folder, workspaces) {
        return Err(CoreError::Workspace(format!(
            "the folder {} is Workspace '{}''s, which exists; `brood rm {} --claude-data remove` \
             removes both",
            folder.display(),
            workspace.name,
            workspace.name
        )));
    }
    remove_folder(data, name)?;
    Ok(Some(folder))
}

/// Removes the folder of Claude Code's data that the container of the Workspace `name`, gone now,
/// named by its label `label`, and its record beside it (§10). A label whose folder has no record
/// of that name beside it names no folder of Brood's, and nothing is removed. Gives the folder; its
/// volume of §8 is the caller's to remove.
pub fn remove_of(label: &str, name: &str) -> Result<Option<PathBuf>, CoreError> {
    let folder = PathBuf::from(label);
    let clean = folder.is_absolute()
        && folder
            .components()
            .all(|c| !matches!(c, std::path::Component::ParentDir));
    let ours = clean && folder.file_name().and_then(|n| n.to_str()) == Some(name);
    let Some(data) = folder.parent().filter(|_| ours) else {
        return Ok(None);
    };
    if !data.join(format!("{name}{RECORD}")).is_file() {
        return Ok(None);
    }
    remove_folder(data, name)?;
    Ok(Some(folder))
}

/// Removes `<data>/<name>` without following a symbolic link in it, then its record (§3, §10).
fn remove_folder(data: &Path, name: &str) -> Result<(), CoreError> {
    match std::fs::remove_dir_all(data.join(name)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(CoreError::Io(e)),
        _ => {}
    }
    match std::fs::remove_file(data.join(format!("{name}{RECORD}"))) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(CoreError::Io(e)),
        _ => Ok(()),
    }
}

/// Fails the start where an entry of `read_only`, read for it, has vanished, or became a symbolic
/// link, by the engine's create (§6).
pub fn still_there(read_only: &[PathBuf]) -> Result<(), CoreError> {
    for entry in read_only {
        let there = std::fs::symlink_metadata(entry).is_ok_and(|m| !m.file_type().is_symlink());
        if !there {
            return Err(CoreError::Workspace(format!(
                "the entry {} of the host's Claude Code folder vanished or became a symbolic link \
                 while the Workspace was created; start it again",
                entry.display()
            )));
        }
    }
    Ok(())
}

/// A bind of the host's `source` at `target`.
fn bind(source: &Path, target: String, read_only: bool) -> Mount {
    Mount {
        kind: MountKind::Bind,
        source: Some(source.display().to_string()),
        target,
        read_only,
        subpath: None,
        tmpfs: Default::default(),
    }
}

/// Refuses a Definition that mounts at the seed's place, or sets the seed's variable (§6).
pub fn refuse_seed(definition: &Definition) -> Result<(), CoreError> {
    let file = definition.file.display();
    let seed = crate::mount_target(SEED_TARGET);
    let own = std::iter::once(&definition.workspace_mount).chain(&definition.mounts);
    if let Some(mount) = own.into_iter().find(|m| {
        let at = crate::mount_target(&m.target);
        at.starts_with(&seed) || seed.starts_with(&at)
    }) {
        return Err(CoreError::Workspace(format!(
            "{file}: the mount {} → {} meets {SEED_TARGET}, where brood gives the host's plugins of \
             Claude Code; mount it elsewhere",
            mount.source.as_deref().unwrap_or("(none)"),
            mount.target
        )));
    }
    let env = definition.container_env.contains_key(SEED_VARIABLE);
    if env || definition.remote_env.contains_key(SEED_VARIABLE) {
        let property = if env { "containerEnv" } else { "remoteEnv" };
        return Err(CoreError::Workspace(format!(
            "{file}: {property} sets {SEED_VARIABLE}, which brood sets to {SEED_TARGET}, the host's \
             plugins of Claude Code; drop it"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Verifies: OPS-claude-data-kept-per-workspace
    use super::*;
    use crate::ContainerSpec;
    use crate::fake::FakeBackend;
    use crate::logins::Source;
    use crate::settings::Filled;
    use crate::workspace::{Phase, Request, Settled, plan, start, up_with};
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;

    /// A host of the test's own: its home, its data folder, and a source `alpha`.
    struct Host {
        root: PathBuf,
        home: PathBuf,
        vars: Vec<(String, String)>,
    }

    impl Host {
        fn new(case: &str) -> Self {
            let root = std::env::temp_dir().join(format!("brood-cd-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let root = std::fs::canonicalize(root).unwrap();
            let home = root.join("home");
            std::fs::create_dir_all(home.join(".claude")).unwrap();
            let vars = vec![
                ("HOME".into(), home.display().to_string()),
                (
                    "XDG_DATA_HOME".into(),
                    root.join("data").display().to_string(),
                ),
            ];
            Self { root, home, vars }
        }

        fn env(&self) -> impl Fn(&str) -> Option<String> + Sync + '_ {
            |name: &str| {
                let found = self.vars.iter().find(|(n, _)| n == name);
                found.map(|(_, v)| v.clone())
            }
        }

        fn claude(&self) -> PathBuf {
            self.home.join(".claude")
        }

        fn data(&self) -> PathBuf {
            self.root.join("data/brood/claude")
        }

        /// The source `<root>/<at>/alpha`, holding `definition`.
        fn source(&self, at: &str, definition: &str) -> PathBuf {
            let source = self.root.join(at).join("alpha");
            std::fs::create_dir_all(source.join(".devcontainer")).unwrap();
            std::fs::write(source.join(".devcontainer/devcontainer.json"), definition).unwrap();
            source
        }

        /// Starts `source` with the settings `filled` on `backend`, and gives what it said.
        async fn start(
            &self,
            backend: &FakeBackend,
            source: &Path,
            filled: Filled,
        ) -> (
            Result<crate::workspace::Up, CoreError>,
            Vec<(String, String)>,
        ) {
            let phases = Mutex::new(Vec::new());
            let progress = |p: Phase| {
                let detail = p.detail().unwrap_or_default().to_string();
                phases.lock().unwrap().push((p.key().to_string(), detail));
            };
            let settled = Settled {
                request: Request::default(),
                filled,
            };
            let env = self.env();
            let up = start(
                || Ok(backend),
                source.to_str().unwrap(),
                None,
                "1000:1000",
                &env,
                settled,
                &progress,
            )
            .await;
            (up, phases.into_inner().unwrap())
        }
    }

    impl Drop for Host {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    const IMAGE: &str = r#"{ "image": "debian" }"#;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn created(backend: &FakeBackend) -> ContainerSpec {
        backend.created.lock().unwrap().last().unwrap().clone()
    }

    /// Each mount of `spec` from the host, as (source, target, read-only).
    fn binds(spec: &ContainerSpec) -> Vec<(String, String, bool)> {
        let binds = spec.mounts.iter().filter(|m| m.kind == MountKind::Bind);
        binds
            .map(|m| (m.source.clone().unwrap(), m.target.clone(), m.read_only))
            .collect()
    }

    fn engine_was_asked_to_build(backend: &FakeBackend) -> bool {
        let calls = backend.calls.lock().unwrap();
        calls.iter().any(|c| c.starts_with("pull") || c == "create")
            || !backend.created.lock().unwrap().is_empty()
    }

    #[test]
    fn the_data_folder_is_refused_where_it_meets_the_home_a_login_or_broods_own_folders() {
        let host = Host::new("refused-folder");
        let env = host.env();
        let home = host.home.display().to_string();
        for (folder, why) in [
            ("relative/data".to_string(), "absolute"),
            (home.clone(), "is the home"),
            (host.root.display().to_string(), "is the home"),
            ("/".into(), "is the home"),
            (format!("{home}/.claude"), "Claude Code"),
            (format!("{home}/.claude/data"), "Claude Code"),
            (format!("{home}/.config"), "gh"),
            (format!("{home}/.config/gh/x"), "gh"),
            (format!("{home}/.config/brood"), "brood's own"),
            (format!("{home}/.config/brood/data"), "brood's own"),
            (format!("{home}/.cache"), "brood's own"),
            (format!("{home}/.cache/brood/x"), "brood's own"),
            (format!("{home}/.local/state"), "brood's own"),
            (format!("{home}/.local/state/brood"), "brood's own"),
            // Dots are removed before the comparison.
            (format!("{home}/x/../.claude"), "Claude Code"),
        ] {
            let why_not = refused_folder(Path::new(&folder), &env);
            assert!(
                why_not.as_deref().is_some_and(|w| w.contains(why)),
                "{folder}: {why_not:?}"
            );
        }
        for folder in [format!("{home}/claude-data"), "/srv/claude".into()] {
            assert_eq!(refused_folder(Path::new(&folder), &env), None, "{folder}");
        }
        // Unset, it lies under XDG_DATA_HOME, else under ~/.local/share.
        assert_eq!(default_folder(&env), Some(host.data()));
        let without = |name: &str| (name == "HOME").then(|| home.clone());
        assert_eq!(
            default_folder(&without),
            Some(host.home.join(".local/share/brood/claude"))
        );
        assert_eq!(default_folder(&|_| None), None);
    }

    #[test]
    fn the_settings_refuse_a_data_folder_that_meets_the_home_and_keep_a_good_one() {
        let host = Host::new("settings");
        let env = host.env();
        let key = crate::settings::CLAUDE_DATA_FOLDER;
        let change =
            |value: &str| crate::settings::change(&env, &[(key.into(), Some(value.into()))]);
        for refused in ["relative", host.home.to_str().unwrap()] {
            let error = change(refused).unwrap_err().to_string();
            assert!(error.contains(key), "{error}");
        }
        let claude = host.claude().join("data");
        let error = change(claude.to_str().unwrap()).unwrap_err().to_string();
        assert!(error.contains("Claude Code"), "{error}");
        let good = host.root.join("elsewhere");
        let kept = change(good.to_str().unwrap()).unwrap();
        let filled = kept.start("/src", Default::default(), &env).filled;
        assert_eq!(filled.claude_data, Some(good));
    }

    #[tokio::test]
    async fn a_new_workspace_gets_its_folder_its_record_and_the_label() {
        let host = Host::new("new");
        let source = host.source("src", IMAGE);
        let backend = FakeBackend::default();
        let (up, phases) = host.start(&backend, &source, Filled::default()).await;
        up.unwrap();
        let folder = host.data().join("alpha");
        assert_eq!(mode(&folder), 0o700);
        for place in PLACES {
            assert_eq!(mode(&folder.join(place)), 0o700, "{place}");
        }
        let record = host.data().join("alpha.brood-source");
        assert_eq!(
            std::fs::read_to_string(&record).unwrap(),
            format!("{}\n", source.display())
        );
        let spec = created(&backend);
        assert_eq!(spec.labels[DATA_LABEL], folder.display().to_string());
        // No bind reaches the record, nor the data folder but the Workspace's own places.
        for (from, _, _) in binds(&spec) {
            let from = PathBuf::from(from);
            assert!(
                !from.starts_with(host.data()) || from.parent() == Some(folder.as_path()),
                "{from:?}"
            );
        }
        // The phase names the folder and that the base and the settings come from the host
        // (§13); nothing is unknown in a folder Brood made.
        let said: Vec<_> = phases
            .iter()
            .filter(|(k, _)| k.starts_with("claude-data"))
            .collect();
        assert_eq!(said.len(), 1, "{said:?}");
        let (_, detail) = said[0];
        assert!(
            detail.contains(&folder.display().to_string())
                && detail.contains("base")
                && detail.contains("settings come from the host"),
            "{detail}"
        );
    }

    #[test]
    fn a_git_urls_password_never_reaches_the_record() {
        for (source, written) in [
            (
                "https://me:secret@example.com/a.git",
                "https://example.com/a.git",
            ),
            (
                "https://ghp_abc123@github.com/o/r.git",
                "https://github.com/o/r.git",
            ),
            ("https://me@example.com/a.git", "https://example.com/a.git"),
            ("https://example.com/a@b.git", "https://example.com/a@b.git"),
            ("https://example.com?x@y", "https://example.com?x@y"),
            ("git@example.com:a.git", "git@example.com:a.git"),
            ("/src/alpha", "/src/alpha"),
        ] {
            assert_eq!(recorded(source), written, "{source}");
        }
    }

    #[tokio::test]
    async fn a_folder_of_another_source_is_refused_before_the_engine_and_one_of_the_same_kept() {
        let host = Host::new("record");
        let first = host.source("first", IMAGE);
        let backend = FakeBackend::default();
        host.start(&backend, &first, Filled::default())
            .await
            .0
            .unwrap();
        // The container goes, the folder stays; another source of the same name is refused.
        let other = host.source("other", IMAGE);
        let backend = FakeBackend::default();
        let (up, _) = host.start(&backend, &other, Filled::default()).await;
        let error = up.unwrap_err().to_string();
        let folder = host.data().join("alpha");
        for part in [
            folder.display().to_string(),
            first.display().to_string(),
            other.display().to_string(),
            "brood claude-data rm alpha".into(),
        ] {
            assert!(error.contains(&part), "{part}: {error}");
        }
        assert!(!engine_was_asked_to_build(&backend));
        // A name never takes the place of a record.
        let data = Data {
            folder: host.data(),
            host: Some(host.claude()),
            target: "/brood/claude".into(),
        };
        let error = data.take_up("alpha.brood-source", "/src").unwrap_err();
        assert!(error.to_string().contains("rename"), "{error}");
        // A folder without a record is no source's.
        std::fs::remove_file(host.data().join("alpha.brood-source")).unwrap();
        let (up, _) = host.start(&backend, &other, Filled::default()).await;
        assert!(up.unwrap_err().to_string().contains("no record"));
        // The same source takes it up, and the phase names it.
        std::fs::write(
            host.data().join("alpha.brood-source"),
            format!("{}\n", first.display()),
        )
        .unwrap();
        // One that holds nothing, as where the pull of its first start failed, is taken up unnamed.
        assert_eq!(
            data.take_up("alpha", first.to_str().unwrap()).unwrap(),
            None
        );
        std::fs::write(folder.join("projects/kept"), "").unwrap();
        let backend = FakeBackend::default();
        let (up, phases) = host.start(&backend, &first, Filled::default()).await;
        up.unwrap();
        let kept = phases.iter().find(|(k, _)| k == "claude-data-kept");
        assert!(
            kept.is_some_and(|(_, d)| d.contains(&folder.display().to_string())),
            "{phases:?}"
        );
        assert!(folder.join("projects/kept").exists());
    }

    #[tokio::test]
    async fn the_base_is_writable_each_place_the_workspaces_own_and_every_other_entry_read_only() {
        let host = Host::new("layout");
        let claude = host.claude();
        for file in [
            ".credentials.json",
            ".claude.json",
            "history.jsonl",
            ".credentials.json.lock",
            "statusline.sh",
            "an-unknown-entry",
        ] {
            std::fs::write(claude.join(file), "").unwrap();
        }
        std::fs::create_dir_all(claude.join("hooks")).unwrap();
        std::fs::create_dir_all(claude.join("projects/-src-other")).unwrap();
        let source = host.source("src", IMAGE);
        let backend = FakeBackend::default();
        let (up, phases) = host.start(&backend, &source, Filled::default()).await;
        up.unwrap();
        let spec = created(&backend);
        let binds = binds(&spec);
        let at = |target: &str| binds.iter().find(|(_, t, _)| t == target).cloned();
        let claude_text = claude.display().to_string();
        assert_eq!(
            at("/brood/claude"),
            Some((claude_text, "/brood/claude".into(), false))
        );
        let own = host.data().join("alpha");
        for place in PLACES {
            let target = format!("/brood/claude/{place}");
            let source = own.join(place).display().to_string();
            assert_eq!(
                at(&target),
                Some((source, target.clone(), false)),
                "{place}"
            );
        }
        for entry in [
            "statusline.sh",
            "an-unknown-entry",
            "hooks",
            "settings.json",
            "CLAUDE.md",
        ] {
            let target = format!("/brood/claude/{entry}");
            let source = claude.join(entry).display().to_string();
            assert_eq!(at(&target), Some((source, target.clone(), true)), "{entry}");
        }
        // No shared entry is bound over the base, and the login never alone.
        for (from, target, _) in &binds {
            let name = Path::new(target).file_name().unwrap().to_str().unwrap();
            assert!(!is_shared(name), "{target}");
            assert!(!from.ends_with(".credentials.json"), "{from}");
        }
        // No place is bound read-only.
        for (_, target, read_only) in &binds {
            let place = target.strip_prefix("/brood/claude/").unwrap_or_default();
            assert!(!(PLACES.contains(&place) && *read_only), "{target}");
        }
        // The seed: the host's plugins read-only, and its variable.
        let plugins = claude.join("plugins").display().to_string();
        assert_eq!(at(SEED_TARGET), Some((plugins, SEED_TARGET.into(), true)));
        assert!(spec.env.contains(&format!("{SEED_VARIABLE}={SEED_TARGET}")));
        // Only the unknown entries are named, and the hook script is one.
        let shared: Vec<_> = phases
            .iter()
            .filter(|(k, _)| k == "claude-data-shared")
            .collect();
        assert_eq!(shared.len(), 1, "{phases:?}");
        let named = &shared[0].1;
        assert!(
            named.contains("an-unknown-entry")
                && named.contains("statusline.sh")
                && named.contains("hooks")
                && !named.contains("settings.json")
                && !named.contains("projects")
                && !named.contains(".claude.json"),
            "{named}"
        );
        // The host's own transcripts stay out of the Workspace's folder.
        assert!(!own.join("projects/-src-other").exists());
    }

    #[tokio::test]
    async fn the_entries_of_an_older_name_and_of_mcp_stay_shared_and_unnamed() {
        let host = Host::new("shared");
        for file in [
            ".config.json",
            "mcp-needs-auth-cache.json",
            "mcp-event-cursors.json",
        ] {
            std::fs::write(host.claude().join(file), "").unwrap();
        }
        let source = host.source("src", IMAGE);
        let backend = FakeBackend::default();
        let (up, phases) = host.start(&backend, &source, Filled::default()).await;
        up.unwrap();
        let binds = binds(&created(&backend));
        for file in [
            ".config.json",
            "mcp-needs-auth-cache.json",
            "mcp-event-cursors.json",
        ] {
            assert!(binds.iter().all(|(f, _, _)| !f.ends_with(file)), "{file}");
        }
        assert!(
            phases.iter().all(|(k, _)| k != "claude-data-shared"),
            "{phases:?}"
        );
    }

    #[tokio::test]
    async fn a_hosts_missing_settings_and_places_are_made_first_with_their_modes() {
        let host = Host::new("missing");
        let claude = host.claude();
        std::fs::write(claude.join("settings.json"), r#"{"model":"x"}"#).unwrap();
        let source = host.source("src", IMAGE);
        let backend = FakeBackend::default();
        host.start(&backend, &source, Filled::default())
            .await
            .0
            .unwrap();
        // One there keeps what it holds.
        assert_eq!(
            std::fs::read_to_string(claude.join("settings.json")).unwrap(),
            r#"{"model":"x"}"#
        );
        for (file, content) in [
            ("CLAUDE.md", ""),
            ("keybindings.json", r#"{"bindings": []}"#),
        ] {
            assert_eq!(std::fs::read_to_string(claude.join(file)).unwrap(), content);
            assert_eq!(mode(&claude.join(file)), 0o600, "{file}");
        }
        for folder in SETTINGS_FOLDERS.iter().chain(PLACES) {
            assert_eq!(mode(&claude.join(folder)), 0o700, "{folder}");
        }
        // So every source of a bind exists before the engine's create.
        for (from, _, _) in binds(&created(&backend)) {
            assert!(std::fs::symlink_metadata(&from).is_ok(), "{from}");
        }
    }

    #[tokio::test]
    async fn a_symbolic_link_at_the_top_of_the_hosts_folder_is_refused_before_the_engine() {
        let host = Host::new("links");
        let claude = host.claude();
        std::fs::create_dir_all(claude.join("real")).unwrap();
        let source = host.source("src", IMAGE);
        for (name, to) in [
            ("into", claude.join("real")),
            ("out", host.root.clone()),
            ("to-projects", claude.join("projects")),
            ("to-root", PathBuf::from("/")),
            ("dangling", host.root.join("nowhere")),
            ("plugins", claude.join("real")),
        ] {
            let _ = std::fs::remove_dir_all(claude.join("plugins"));
            std::os::unix::fs::symlink(&to, claude.join(name)).unwrap();
            let backend = FakeBackend::default();
            let (up, _) = host.start(&backend, &source, Filled::default()).await;
            let error = up.unwrap_err().to_string();
            assert!(
                error.contains(&format!("entry {name} ")) && error.contains("symbolic link"),
                "{name}: {error}"
            );
            assert!(!engine_was_asked_to_build(&backend), "{name}");
            std::fs::remove_file(claude.join(name)).unwrap();
        }
    }

    #[tokio::test]
    async fn an_entry_that_vanishes_before_the_create_fails_the_start_by_its_name() {
        let host = Host::new("vanish");
        let entry = host.claude().join("agents-old");
        std::fs::create_dir_all(&entry).unwrap();
        let source = host.source("src", IMAGE);
        let backend = FakeBackend::default();
        let mut planned = plan(&source, &host.env()).unwrap();
        planned.programs = Default::default();
        // It goes while the image is pulled, after Brood read the names.
        let progress = |p: Phase| {
            if matches!(p, Phase::Pulling(_)) {
                let _ = std::fs::remove_dir_all(&entry);
            }
        };
        let error = up_with(&backend, planned, &progress).await.unwrap_err();
        assert!(error.to_string().contains("agents-old"), "{error}");
        assert!(backend.created.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_definition_at_the_seeds_place_or_with_its_variable_is_refused() {
        let host = Host::new("seed");
        for (at, definition, why) in [
            (
                "mount",
                r#"{ "image": "debian", "mounts": [ "type=volume,source=p,target=/brood/claude-plugins" ] }"#,
                "/brood/claude-plugins",
            ),
            (
                "inside",
                r#"{ "image": "debian", "mounts": [ "type=volume,source=p,target=/brood/claude-plugins/x" ] }"#,
                "/brood/claude-plugins",
            ),
            (
                "container-env",
                r#"{ "image": "debian", "containerEnv": { "CLAUDE_CODE_PLUGIN_SEED_DIR": "/p" } }"#,
                "containerEnv",
            ),
            (
                "remote-env",
                r#"{ "image": "debian", "remoteEnv": { "CLAUDE_CODE_PLUGIN_SEED_DIR": "/p" } }"#,
                "remoteEnv",
            ),
        ] {
            let source = host.source(at, definition);
            let error = plan(&source, &host.env()).unwrap_err().to_string();
            assert!(error.contains(why), "{at}: {error}");
        }
    }

    #[tokio::test]
    async fn a_definition_that_reaches_the_data_folder_is_refused() {
        let host = Host::new("reach");
        let outside = host.root.join("outside");
        let data = outside.join("data");
        let filled = |data: &Path| Filled {
            claude_data: Some(data.to_path_buf()),
            ..Filled::default()
        };
        let mount = |path: &Path| {
            format!(
                r#"{{ "image": "debian", "mounts": [ "type=bind,source={},target=/x" ] }}"#,
                path.display()
            )
        };
        let refused = async |source: &Path, data: &Path| {
            let backend = FakeBackend::default();
            let (up, _) = host.start(&backend, source, filled(data)).await;
            let error = up.unwrap_err().to_string();
            assert!(!engine_was_asked_to_build(&backend));
            error
        };
        for (at, reached) in [
            ("is", data.clone()),
            ("in", data.join("alpha")),
            ("holds", outside.clone()),
        ] {
            let source = host.source(at, &mount(&reached));
            let error = refused(&source, &data).await;
            assert!(error.contains("brood's own folder"), "{at}: {error}");
        }
        // A Workspace folder in it, and one around it.
        let inside = data.join("ws/alpha");
        std::fs::create_dir_all(inside.join(".devcontainer")).unwrap();
        std::fs::write(inside.join(".devcontainer/devcontainer.json"), IMAGE).unwrap();
        let around = host.source("around", IMAGE);
        for (source, data) in [
            (inside, data.clone()),
            (around.clone(), around.join("data")),
        ] {
            let error = refused(&source, &data).await;
            assert!(
                error.contains("Workspace folder") && error.contains("brood's own folder"),
                "{source:?}: {error}"
            );
        }
    }

    #[tokio::test]
    async fn an_unreadable_login_file_is_never_read_and_the_start_goes_on() {
        let host = Host::new("unreadable");
        let login = host.claude().join(".credentials.json");
        std::fs::write(&login, "{}").unwrap();
        std::fs::set_permissions(&login, std::fs::Permissions::from_mode(0o000)).unwrap();
        let source = host.source("src", IMAGE);
        let backend = FakeBackend::default();
        host.start(&backend, &source, Filled::default())
            .await
            .0
            .unwrap();
        std::fs::set_permissions(&login, std::fs::Permissions::from_mode(0o600)).unwrap();
    }

    #[tokio::test]
    async fn the_container_starts_again_under_the_homes_rule() {
        let host = Host::new("again");
        std::fs::write(host.claude().join("an-unknown-entry"), "").unwrap();
        let source = host.source("src", IMAGE);
        let backend = FakeBackend::default();
        host.start(&backend, &source, Filled::default())
            .await
            .0
            .unwrap();
        let spec = created(&backend);
        let planned = plan(&source, &host.env()).unwrap();
        let binds: Vec<(String, String)> =
            binds(&spec).into_iter().map(|(s, t, _)| (s, t)).collect();
        let labelled = PathBuf::from(&spec.labels[DATA_LABEL]);
        let refuse = |binds: &[(String, String)], label: Option<&Path>| {
            let file = &planned.definition.file;
            planned
                .held
                .refuse("alpha", file, binds, Some(&source), label)
        };
        refuse(&binds, Some(&labelled)).unwrap();
        // Without the label, the places of the data folder are no mounts of Brood's.
        let error = refuse(&binds, None).unwrap_err().to_string();
        assert!(error.contains("/projects"), "{error}");
        // Another Workspace's folder of data does not pass, nor what is no place in its own.
        let beta = host.data().join("beta");
        for (from, label) in [
            (beta.join("projects"), labelled.clone()),
            (beta.join("projects"), beta.clone()),
            (labelled.join("other"), labelled.clone()),
        ] {
            let bind = [(from.display().to_string(), "/brood/claude/x".into())];
            let error = refuse(&bind, Some(&label)).unwrap_err().to_string();
            assert!(error.contains(&from.display().to_string()), "{error}");
        }
        // Without the label, or with one whose record is not beside it, an entry of the host's
        // folder is no mount of Brood's; nor is the login alone, a place, or an entry elsewhere.
        let claude = host.claude();
        let at = |entry: &str, target: &str| {
            [(claude.join(entry).display().to_string(), target.to_string())]
        };
        let unrecorded = host.root.join("alpha");
        for (bind, label) in [
            (at("projects", "/x"), None),
            (at("settings.json", "/brood/claude/settings.json"), None),
            (
                at("settings.json", "/brood/claude/settings.json"),
                Some(&unrecorded),
            ),
            (
                at(".credentials.json", "/brood/claude/.credentials.json"),
                Some(&labelled),
            ),
            (at("projects", "/brood/claude/projects"), Some(&labelled)),
            (at("settings.json", "/elsewhere"), Some(&labelled)),
            (at("plugins", "/brood/claude/plugins"), Some(&labelled)),
        ] {
            let error = refuse(&bind, label.map(PathBuf::as_path));
            assert!(error.is_err(), "{bind:?} {label:?}");
        }
        refuse(&at("plugins", SEED_TARGET), Some(&labelled)).unwrap();
        // Where claude.dataFolder moved since, the label still names the container's own.
        let moved = host.root.join("moved");
        let filled = Filled {
            claude_data: Some(moved),
            ..Filled::default()
        };
        let settled = Settled {
            request: Request::default(),
            filled,
        };
        let replanned = crate::workspace::plan_settled(&source, &host.env(), settled).unwrap();
        let file = &replanned.definition.file;
        let label = Some(labelled.as_path());
        replanned
            .held
            .refuse("alpha", file, &binds, Some(&source), label)
            .unwrap();
        // A place the host lost since is made again at the start.
        std::fs::remove_dir_all(host.claude().join("rm-guard")).unwrap();
        std::fs::remove_dir_all(host.data().join("alpha/state")).unwrap();
        // The start tells a container with the login by its binds of its own folder (§5, §8).
        let info = crate::ContainerInfo {
            labels: spec.labels.clone(),
            binds: binds.clone(),
            ..Default::default()
        };
        let backend = FakeBackend {
            info,
            containers: Mutex::new(vec![crate::ContainerSummary {
                id: "c1".into(),
                state: "exited".into(),
                labels: spec.labels.clone(),
            }]),
            ..FakeBackend::default()
        };
        let planned = plan(&source, &host.env()).unwrap();
        up_with(&backend, planned, &|_| {}).await.unwrap();
        assert!(host.claude().join("rm-guard").is_dir());
        assert!(host.data().join("alpha/state").is_dir());
        // An entry it binds that went since fails the start by its name, before the engine
        // starts it.
        std::fs::remove_file(host.claude().join("an-unknown-entry")).unwrap();
        let info = crate::ContainerInfo {
            labels: spec.labels.clone(),
            binds: binds.clone(),
            ..Default::default()
        };
        let backend = FakeBackend {
            info,
            containers: Mutex::new(vec![crate::ContainerSummary {
                id: "c1".into(),
                state: "exited".into(),
                labels: spec.labels.clone(),
            }]),
            ..FakeBackend::default()
        };
        let planned = plan(&source, &host.env()).unwrap();
        let error = up_with(&backend, planned, &|_| {}).await.unwrap_err();
        assert!(error.to_string().contains("an-unknown-entry"), "{error}");
        assert!(
            backend
                .calls
                .lock()
                .unwrap()
                .iter()
                .all(|c| !c.starts_with("start"))
        );
        // A running container needs nothing made: its `up` writes nothing into the host's folder,
        // and an entry gone since fails it not, as nothing is bound anew.
        std::fs::remove_dir_all(host.claude().join("rm-guard")).unwrap();
        let info = crate::ContainerInfo {
            labels: spec.labels.clone(),
            binds,
            ..Default::default()
        };
        let backend = FakeBackend {
            info,
            containers: Mutex::new(vec![crate::ContainerSummary {
                id: "c1".into(),
                state: "running".into(),
                labels: spec.labels.clone(),
            }]),
            ..FakeBackend::default()
        };
        let planned = plan(&source, &host.env()).unwrap();
        up_with(&backend, planned, &|_| {}).await.unwrap();
        assert!(!host.claude().join("rm-guard").exists());
    }

    /// The request of a start or rebuild with the logins of `text`.
    fn with_logins(text: &str) -> Request {
        Request {
            logins: Some(crate::logins::Logins::parse(text).unwrap()),
            ..Request::default()
        }
    }

    /// Rebuilds `alpha` on `backend`, whose container is the last one created, with `request`.
    async fn rebuilt(
        host: &Host,
        backend: &mut FakeBackend,
        request: Request,
    ) -> (
        Result<crate::workspace::Up, CoreError>,
        Vec<(String, String)>,
    ) {
        backend.info.labels = created(backend).labels;
        let phases = Mutex::new(Vec::new());
        let progress = |p: Phase| {
            let detail = p.detail().unwrap_or_default().to_string();
            phases.lock().unwrap().push((p.key().to_string(), detail));
        };
        let env = host.env();
        let up = crate::rebuild::rebuild(
            &*backend,
            "alpha",
            "1000:1000",
            &env,
            request,
            false,
            &progress,
        )
        .await;
        (up, phases.into_inner().unwrap())
    }

    /// Asserts that `spec` mounts the Workspace's volume alone of Claude Code, at the target, and
    /// binds no host path for it, as a container without the login does (§8).
    fn bound_withheld(host: &Host, spec: &ContainerSpec) {
        let of_claude: Vec<_> = spec
            .mounts
            .iter()
            .filter(|m| {
                m.target.starts_with("/brood/claude")
                    || m.source
                        .as_deref()
                        .is_some_and(|s| s.starts_with(host.claude().to_str().unwrap()))
                    || m.source
                        .as_deref()
                        .is_some_and(|s| s.starts_with(host.data().to_str().unwrap()))
            })
            .map(|m| {
                (
                    m.kind,
                    m.source.clone().unwrap(),
                    m.target.clone(),
                    m.read_only,
                )
            })
            .collect();
        assert_eq!(
            of_claude,
            [(
                MountKind::Volume,
                "brood-claude-alpha".to_string(),
                "/brood/claude".to_string(),
                false
            )],
            "{:?}",
            spec.mounts
        );
        assert!(
            spec.env
                .contains(&"CLAUDE_CONFIG_DIR=/brood/claude".to_string())
        );
        assert!(spec.env.iter().all(|e| !e.starts_with(SEED_VARIABLE)));
        assert_eq!(
            spec.labels[DATA_LABEL],
            host.data().join("alpha").display().to_string()
        );
    }

    /// The commands `backend` ran as root that change an owner.
    fn chowns(backend: &FakeBackend) -> Vec<Vec<String>> {
        let runs = backend.runs.lock().unwrap();
        runs.iter()
            .filter(|(command, user, _)| user.as_deref() == Some("0") && command[0] == "chown")
            .map(|(command, _, _)| command.clone())
            .collect()
    }

    #[tokio::test]
    async fn without_the_login_the_workspace_keeps_its_data_in_a_volume_and_nothing_of_the_host() {
        let host = Host::new("withheld");
        std::fs::write(host.claude().join("settings.json"), "{}").unwrap();
        let source = host.source("src", r#"{ "image": "debian", "remoteUser": "vscode" }"#);
        let backend = FakeBackend::default();
        let settled = Settled {
            request: with_logins("host:gh"),
            filled: Filled::default(),
        };
        let phases = Mutex::new(Vec::new());
        let progress = |p: Phase| {
            let detail = p.detail().unwrap_or_default().to_string();
            phases.lock().unwrap().push((p.key().to_string(), detail));
        };
        let env = host.env();
        start(
            || Ok(&backend),
            source.to_str().unwrap(),
            None,
            "1000:1000",
            &env,
            settled,
            &progress,
        )
        .await
        .unwrap();
        let spec = created(&backend);
        bound_withheld(&host, &spec);
        // The volume is there before the container, and its target goes to the remote user after
        // the start.
        let calls = backend.calls.lock().unwrap().clone();
        let volume = calls.iter().position(|c| c == "volume brood-claude-alpha");
        let create = calls.iter().rposition(|c| c == "create");
        assert!(volume.is_some() && volume < create, "{calls:?}");
        assert!(
            chowns(&backend).contains(
                &["chown", "-R", "-h", "vscode:", "/brood/claude"]
                    .map(String::from)
                    .to_vec()
            ),
            "{:?}",
            chowns(&backend)
        );
        // The Workspace's folder holds nothing the container sees, and nothing of the host's
        // folder is made.
        let own = host.data().join("alpha");
        assert_eq!(std::fs::read_dir(&own).unwrap().count(), 0);
        assert!(host.data().join("alpha.brood-source").is_file());
        assert!(!host.claude().join("projects").exists());
        // The phase names the volume, and says that neither the base nor the settings come from
        // the host.
        let phases = phases.into_inner().unwrap();
        let said = phases.iter().find(|(k, _)| k == "claude-data");
        assert!(
            said.is_some_and(|(_, d)| d.contains("the volume brood-claude-alpha")
                && d.contains("neither the login, nor the base, nor the settings")),
            "{phases:?}"
        );
    }

    // Verifies: G-34
    #[tokio::test]
    async fn root_under_a_rootful_engine_gets_no_login_of_claude_and_the_phase_says_how_to() {
        let users = [
            ("", true),
            (r#", "remoteUser": "root""#, true),
            (r#", "containerUser": "0""#, true),
            (
                r#", "mounts": ["source=${localEnv:HOME}/.claude,target=/brood/claude,type=bind"]"#,
                true,
            ),
            (r#", "remoteUser": "vscode""#, false),
            (
                r#", "containerUser": "root", "remoteUser": "vscode""#,
                false,
            ),
        ];
        for (rootful, (user, root)) in [false, true]
            .into_iter()
            .flat_map(|rootful| users.map(|user| (rootful, user)))
        {
            let host = Host::new("root-rootful");
            let text = format!(r#"{{ "image": "debian"{user} }}"#);
            let source = host.source("src", &text);
            let backend = FakeBackend {
                rootful,
                ..Default::default()
            };
            let settled = Settled {
                request: with_logins("host"),
                filled: Filled::default(),
            };
            let phases = Mutex::new(Vec::new());
            let progress = |p: Phase| {
                let detail = p.detail().unwrap_or_default().to_string();
                phases.lock().unwrap().push((p.key().to_string(), detail));
            };
            let env = host.env();
            let at = format!("{text} rootful={rootful}");
            let up = start(
                || Ok(&backend),
                source.to_str().unwrap(),
                None,
                "1000:1000",
                &env,
                settled,
                &progress,
            )
            .await
            .expect(&at);
            let spec = created(&backend);
            let withheld = rootful && root;
            // The logins the start reports are those the container got, which a host without the
            // login is told it lacks (SEC-logins-given-from-host §9).
            let claude = up.logins.map(|l| l.claude);
            let expected = if withheld { Source::None } else { Source::Host };
            assert_eq!(claude, Some(expected), "{at}");
            let label = &spec.labels[crate::logins::LOGINS_LABEL];
            assert_eq!(label, if withheld { "host:gh" } else { "host" }, "{at}");
            let phases = phases.into_inner().unwrap();
            let said = phases.iter().find(|(k, _)| k == "claude-login-withheld");
            assert_eq!(said.is_some(), withheld, "{at}: {phases:?}");
            if withheld {
                assert!(
                    said.unwrap().1.contains("remoteUser other than root"),
                    "{at}"
                );
                // A target that the Definition's own mount names needs no variable.
                match user.contains("mounts") {
                    true => assert!(
                        binds(&spec)
                            .iter()
                            .all(|(s, _, _)| !s.starts_with(host.claude().to_str().unwrap()))
                    ),
                    false => bound_withheld(&host, &spec),
                }
                // The phases of the logins speak of the folder of its own, not of the host's login.
                let replaced = phases.iter().find(|(k, _)| k == "logins-replaced");
                assert_eq!(
                    replaced.is_some(),
                    user.contains("mounts"),
                    "{at}: {phases:?}"
                );
                assert!(
                    phases
                        .iter()
                        .all(|(_, d)| !d.contains("the host's Claude Code login")),
                    "{at}: {phases:?}"
                );
            } else {
                let base = host.claude().display().to_string();
                assert!(
                    binds(&spec)
                        .iter()
                        .any(|(s, t, _)| *s == base && t == "/brood/claude"),
                    "{at}"
                );
            }
        }
    }

    /// Starts the Workspace `alpha` of `source` without the login, and gives its phases.
    async fn started_without_login(
        host: &Host,
        source: &Path,
        backend: &FakeBackend,
    ) -> (
        Result<crate::workspace::Up, CoreError>,
        Vec<(String, String)>,
    ) {
        let settled = Settled {
            request: with_logins("none"),
            filled: Filled::default(),
        };
        let phases = Mutex::new(Vec::new());
        let progress = |p: Phase| {
            let detail = p.detail().unwrap_or_default().to_string();
            phases.lock().unwrap().push((p.key().to_string(), detail));
        };
        let env = host.env();
        let up = start(
            || Ok(backend),
            source.to_str().unwrap(),
            None,
            "1000:1000",
            &env,
            settled,
            &progress,
        )
        .await;
        (up, phases.into_inner().unwrap())
    }

    #[tokio::test]
    async fn a_volume_of_another_source_or_none_is_refused_and_one_of_the_same_taken_up() {
        let host = Host::new("volume-source");
        let source = host.source("src", IMAGE);
        let own = source.display().to_string();
        let start_with = |labels: Option<&str>| {
            let backend = FakeBackend::default();
            if let Some(labelled) = labels {
                let labels = match labelled {
                    "" => std::collections::HashMap::new(),
                    labelled => volume_labels(labelled),
                };
                backend
                    .made_volumes
                    .lock()
                    .unwrap()
                    .push(("brood-claude-alpha".into(), labels));
            }
            backend
        };
        // A new volume carries the source, as the record names it (§3, §8).
        let backend = start_with(None);
        started_without_login(&host, &source, &backend)
            .await
            .0
            .unwrap();
        // Beside the volume of git's configuration (SEC-git-config-in-a-volume §5).
        let mut made = backend.made_volumes.lock().unwrap().clone();
        made.retain(|(name, _)| name != "brood-git-alpha");
        assert_eq!(
            made,
            [("brood-claude-alpha".to_string(), volume_labels(&own))]
        );
        // One of another source, or without the label, is refused before the engine pulls,
        // builds, or creates anything; the refusal names both and `brood claude-data rm`.
        for labelled in ["/src/other", ""] {
            let backend = start_with(Some(labelled));
            let error = started_without_login(&host, &source, &backend)
                .await
                .0
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("brood-claude-alpha")
                    && error.contains("brood claude-data rm alpha")
                    && error.contains(&own),
                "{error}"
            );
            assert!(!engine_was_asked_to_build(&backend), "{labelled}");
        }
        // One of the same source is taken up and named.
        let backend = start_with(Some(&own));
        let (up, phases) = started_without_login(&host, &source, &backend).await;
        up.unwrap();
        assert!(
            phases
                .iter()
                .any(|(k, d)| k == "claude-data-kept" && d.contains("brood-claude-alpha")),
            "{phases:?}"
        );
    }

    #[test]
    fn a_volume_whose_folder_is_gone_is_listed_by_its_label_and_removed() {
        let host = Host::new("volume-orphan");
        let data = host.data();
        std::fs::create_dir_all(&data).unwrap();
        let volume = crate::VolumeEntry {
            name: "brood-claude-api".into(),
            driver: "local".into(),
            scope: "local".into(),
            mountpoint: String::new(),
            created: String::new(),
            labels: volume_labels("/src/api"),
        };
        let other = crate::VolumeEntry {
            name: "dc-projects".into(),
            labels: Default::default(),
            ..volume.clone()
        };
        // One of the name without the label is none of Brood's: neither listed nor removed.
        let unlabelled = crate::VolumeEntry {
            name: "brood-claude-notes".into(),
            labels: Default::default(),
            ..volume.clone()
        };
        let volumes = [volume, other, unlabelled];
        assert!(has_own_volume(&volumes, "api") && !has_own_volume(&volumes, "notes"));
        let sizes = std::collections::HashMap::from([("brood-claude-api".to_string(), 7)]);
        let kept = list(&data, &[], &volumes, Some(&sizes)).unwrap();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(kept[0].name, "api");
        assert_eq!(kept[0].source.as_deref(), Some("/src/api"));
        assert_eq!(kept[0].volume.as_deref(), Some("brood-claude-api"));
        assert_eq!(kept[0].size, Some(7));
        assert_eq!(kept[0].workspace, None);
        assert_eq!(kept[0].folder, None);
        // It is removed by its name; without a folder or a volume, the name is refused.
        assert_eq!(remove_kept(&data, "api", &[], true).unwrap(), None);
        assert!(remove_kept(&data, "api", &[], false).is_err());
        // A Workspace of the name holds it.
        let workspace = crate::workspace::Workspace {
            name: "api".into(),
            source: "/src/api".into(),
            state: "exited".into(),
            container: "c1".into(),
            display: false,
            logins: None,
            git: None,
            claude_data: None,
            again: Default::default(),
        };
        let error = remove_kept(&data, "api", &[workspace], true).unwrap_err();
        assert!(
            error.to_string().contains("--claude-data remove"),
            "{error}"
        );
    }

    // Verifies: G-38
    #[tokio::test]
    async fn a_rebuild_keeps_the_folder_and_binds_it_as_the_new_logins_ask() {
        let host = Host::new("rebuild");
        let source = host.source("src", IMAGE);
        let mut backend = FakeBackend::default();
        host.start(&backend, &source, Filled::default())
            .await
            .0
            .unwrap();
        let own = host.data().join("alpha");
        std::fs::write(own.join("projects/kept.jsonl"), "").unwrap();
        // Without the login: the folder stays, and the volume alone is mounted.
        let (up, phases) = rebuilt(&host, &mut backend, with_logins("host:gh")).await;
        up.unwrap();
        bound_withheld(&host, &created(&backend));
        assert!(
            phases.iter().any(|(k, _)| k == "claude-data-kept"),
            "{phases:?}"
        );
        assert!(own.join("projects/kept.jsonl").exists());
        // With it again: the data of each use is bound again.
        let (up, _) = rebuilt(&host, &mut backend, with_logins("host")).await;
        up.unwrap();
        let binds = binds(&created(&backend));
        let projects = own.join("projects").display().to_string();
        assert!(
            binds.contains(&(projects, "/brood/claude/projects".into(), false)),
            "{binds:?}"
        );
        assert!(own.join("projects/kept.jsonl").exists());
    }

    /// A backend whose Workspace `alpha` of `source` an older Brood made: the host's whole Claude
    /// Code folder bound, without the label `brood.claudeData`.
    fn from_before(host: &Host, source: &Path) -> FakeBackend {
        let labels: std::collections::HashMap<String, String> = [
            (
                crate::workspace::NAME_LABEL.to_string(),
                "alpha".to_string(),
            ),
            (
                crate::workspace::SOURCE_LABEL.to_string(),
                source.display().to_string(),
            ),
            (crate::logins::LOGINS_LABEL.to_string(), "host".to_string()),
        ]
        .into();
        FakeBackend {
            info: crate::ContainerInfo {
                labels: labels.clone(),
                binds: vec![(host.claude().display().to_string(), "/brood/claude".into())],
                ..Default::default()
            },
            containers: Mutex::new(vec![crate::ContainerSummary {
                id: "old".into(),
                labels,
                state: "exited".into(),
            }]),
            ..FakeBackend::default()
        }
    }

    #[tokio::test]
    async fn a_container_from_before_is_refused_until_rebuilt_and_its_rebuild_copies_nothing() {
        let host = Host::new("before");
        let source = host.source("src", IMAGE);
        let transcripts = host.claude().join("projects/-workspaces-alpha");
        std::fs::create_dir_all(&transcripts).unwrap();
        std::fs::write(transcripts.join("t.jsonl"), "x").unwrap();
        // Its start is refused before the engine starts it, by its name and the rebuild.
        let backend = from_before(&host, &source);
        let (up, _) = host.start(&backend, &source, Filled::default()).await;
        let error = up.unwrap_err().to_string();
        for named in [
            "'alpha'",
            "`brood rebuild alpha`",
            &host.claude().display().to_string(),
        ] {
            assert!(error.contains(named), "{named}: {error}");
        }
        assert!(
            backend
                .calls
                .lock()
                .unwrap()
                .iter()
                .all(|c| !c.starts_with("start"))
        );
        // Its rebuild makes it anew in the layout, with a new, empty folder.
        let mut backend = from_before(&host, &source);
        let env = host.env();
        crate::rebuild::rebuild(
            &backend,
            "alpha",
            "1000:1000",
            &env,
            Request::default(),
            false,
            &|_| {},
        )
        .await
        .unwrap();
        let own = host.data().join("alpha");
        assert_eq!(std::fs::read_dir(own.join("projects")).unwrap().count(), 0);
        assert_eq!(
            std::fs::read_to_string(transcripts.join("t.jsonl")).unwrap(),
            "x"
        );
        let spec = created(&backend);
        assert_eq!(spec.labels[DATA_LABEL], own.display().to_string());
        // And the new container starts again.
        backend.info.labels = spec.labels.clone();
        backend.info.binds = binds(&spec).into_iter().map(|(s, t, _)| (s, t)).collect();
        for c in backend.containers.lock().unwrap().iter_mut() {
            c.state = "exited".into();
        }
        let planned = plan(&source, &host.env()).unwrap();
        up_with(&backend, planned, &|_| {}).await.unwrap();
    }

    #[tokio::test]
    async fn a_container_without_the_login_starts_again() {
        let host = Host::new("withheld-again");
        let source = host.source("src", IMAGE);
        let backend = FakeBackend::default();
        let settled = Settled {
            request: with_logins("none"),
            filled: Filled::default(),
        };
        let env = host.env();
        start(
            || Ok(&backend),
            source.to_str().unwrap(),
            None,
            "1000:1000",
            &env,
            settled,
            &|_| {},
        )
        .await
        .unwrap();
        let spec = created(&backend);
        let backend = FakeBackend {
            info: crate::ContainerInfo {
                labels: spec.labels.clone(),
                binds: binds(&spec).into_iter().map(|(s, t, _)| (s, t)).collect(),
                ..Default::default()
            },
            containers: Mutex::new(vec![crate::ContainerSummary {
                id: "c1".into(),
                labels: spec.labels.clone(),
                state: "exited".into(),
            }]),
            ..FakeBackend::default()
        };
        let planned = plan(&source, &host.env()).unwrap();
        up_with(&backend, planned, &|_| {}).await.unwrap();
        // Nothing of the host's places is made for it, and nothing in its folder.
        assert!(!host.data().join("alpha/projects").exists());
        assert!(!host.claude().join("projects").exists());
        // The host's whole folder is no mount of Brood's for it.
        let planned = plan(&source, &host.env()).unwrap();
        let mut with_base: Vec<(String, String)> =
            binds(&spec).into_iter().map(|(s, t, _)| (s, t)).collect();
        with_base.push((host.claude().display().to_string(), "/x".into()));
        let label = PathBuf::from(&spec.labels[DATA_LABEL]);
        let file = &planned.definition.file;
        let error = planned
            .held
            .refuse("alpha", file, &with_base, Some(&source), Some(&label))
            .unwrap_err();
        assert!(error.to_string().contains("/.claude → /x"), "{error}");
    }

    #[test]
    fn a_link_out_of_a_folder_is_neither_counted_nor_followed_when_it_goes() {
        let host = Host::new("links-out");
        let data = host.data();
        let outside = host.root.join("outside");
        std::fs::create_dir_all(outside.join("deep")).unwrap();
        std::fs::write(outside.join("deep/big"), vec![0u8; 5000]).unwrap();
        let folder = data.join("alpha");
        std::fs::create_dir_all(folder.join("projects")).unwrap();
        std::fs::write(folder.join("projects/t.jsonl"), "0123456789").unwrap();
        std::os::unix::fs::symlink(&outside, folder.join("projects/out")).unwrap();
        std::os::unix::fs::symlink(outside.join("deep/big"), folder.join("big")).unwrap();
        std::fs::write(data.join("alpha.brood-source"), "/src/alpha\n").unwrap();
        let kept = list(&data, &[], &[], Some(&Default::default())).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].size, Some(10));
        assert_eq!(kept[0].source.as_deref(), Some("/src/alpha"));
        assert_eq!(kept[0].workspace, None);
        assert_eq!(list(&data, &[], &[], None).unwrap()[0].size, None);
        // The volume of a Workspace without the login counts with its folder (§8, §11).
        let sizes = std::collections::HashMap::from([("brood-claude-alpha".to_string(), 32)]);
        assert_eq!(
            list(&data, &[], &[], Some(&sizes)).unwrap()[0].size,
            Some(42)
        );
        remove_kept(&data, "alpha", &[], false).unwrap();
        assert!(!folder.exists() && !data.join("alpha.brood-source").exists());
        assert_eq!(std::fs::read(outside.join("deep/big")).unwrap().len(), 5000);
        // A name that is no folder's, or climbs out, removes nothing.
        for name in ["", ".", "..", "a/b", "alpha", "x.brood-source"] {
            assert!(remove_kept(&data, name, &[], false).is_err(), "{name}");
        }
        assert!(outside.exists());
    }

    #[test]
    fn a_folder_whose_workspace_exists_is_refused_and_a_label_without_its_record_removes_nothing() {
        let host = Host::new("held-folder");
        let data = host.data();
        std::fs::create_dir_all(data.join("alpha/projects")).unwrap();
        std::fs::write(data.join("alpha.brood-source"), "/src/alpha\n").unwrap();
        let workspace = crate::workspace::Workspace {
            name: "alpha".into(),
            source: "/src/alpha".into(),
            state: "exited".into(),
            container: "c1".into(),
            display: false,
            logins: None,
            git: None,
            claude_data: Some(data.join("alpha").display().to_string()),
            again: Default::default(),
        };
        let error =
            remove_kept(&data, "alpha", std::slice::from_ref(&workspace), false).unwrap_err();
        assert!(
            error.to_string().contains("--claude-data remove"),
            "{error}"
        );
        assert!(data.join("alpha").exists());
        assert_eq!(
            list(&data, &[workspace], &[], None).unwrap()[0]
                .workspace
                .as_deref(),
            Some("alpha")
        );
        // A label of a folder without a record beside it, or of another name, is no folder of
        // Brood's.
        let elsewhere = host.root.join("elsewhere/alpha");
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert_eq!(
            remove_of(elsewhere.to_str().unwrap(), "alpha").unwrap(),
            None
        );
        assert!(elsewhere.exists());
        let label = data.join("alpha").display().to_string();
        assert_eq!(remove_of(&label, "beta").unwrap(), None);
        // Nor is a label that climbs, though it leads there, or one that is not absolute.
        std::fs::create_dir_all(data.join("up")).unwrap();
        let climbing = data.join("up/../alpha").display().to_string();
        assert_eq!(remove_of(&climbing, "alpha").unwrap(), None);
        assert_eq!(remove_of("alpha", "alpha").unwrap(), None);
        assert!(data.join("alpha").exists());
        assert_eq!(
            remove_of(&label, "alpha").unwrap(),
            Some(data.join("alpha"))
        );
        assert!(!data.join("alpha").exists() && !data.join("alpha.brood-source").exists());
    }
}
