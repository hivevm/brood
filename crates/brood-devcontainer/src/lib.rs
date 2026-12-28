//! The Definition of a Workspace: finds a source folder's `devcontainer.json`, parses it, and
//! resolves the subset of properties Brood interprets into a model
//! (API-definition-subset-grown-by-adrs). It knows no container engine
//! (ARC-crates-with-local-api §4); `brood-core` starts the container from the model.

mod brood;
mod build;
mod feature;
mod host_requirements;
mod jsonc;
mod lifecycle;
mod mount;
mod ports;
mod run_args;
mod vars;
pub mod vscode;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

pub use brood::{AppPort, BroodCustomizations};
pub use build::{Build, normal};
pub use feature::{
    Feature, FeatureMetadata, FeatureRef, Lock, Version, install_order, is_digest, lock_path,
    locked_digest, option_variable, option_variables, parse_metadata,
};
pub use host_requirements::HostRequirements;
pub use lifecycle::{Command, Lifecycle};
pub use mount::{Mount, MountKind, Tmpfs};
pub use ports::{OnAutoForward, PortAttributes, PortProtocol, PortsAttributes};
pub use run_args::RunArgs;
use serde_json::{Map, Value};
use vars::Variables;
pub use vars::container_substitute;

/// The properties Brood interprets (API-definition-subset-grown-by-adrs §3).
pub const SUBSET: &[&str] = &[
    "name",
    "image",
    "build",
    "workspaceFolder",
    "workspaceMount",
    "remoteUser",
    "containerUser",
    "containerEnv",
    "remoteEnv",
    "mounts",
    "features",
    "overrideFeatureInstallOrder",
    "initializeCommand",
    "onCreateCommand",
    "postCreateCommand",
    "postStartCommand",
    "forwardPorts",
    "portsAttributes",
    "otherPortsAttributes",
    "runArgs",
    "hostRequirements",
    "appPort",
];

/// The properties Brood accepts and names as not acted on (§14); of `hostRequirements`, its
/// `storage` and `gpu` are named so too (API-host-requirements-checked-not-enforced).
pub const NOT_ACTED_ON: &[&str] = &["shutdownAction"];

/// The properties for other tools, which Brood ignores (§5).
pub const IGNORED: &[&str] = &["$schema", "customizations"];

/// Where a Definition lies in a source folder, in the order Brood looks (§2).
pub const LOCATIONS: &[&str] = &[".devcontainer/devcontainer.json", ".devcontainer.json"];

/// A resolved Definition: what the container of a Workspace is started from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    /// The file the Definition was read from.
    pub file: PathBuf,
    pub name: Option<String>,
    /// The image to pull; empty where `build` names a Dockerfile, whose image Brood builds.
    pub image: String,
    /// The Dockerfile the image is built from (ARC-images-built-from-dockerfile).
    pub build: Option<Build>,
    /// The folder in the container that tools open, `/workspaces/<folder>` by default.
    pub workspace_folder: String,
    /// The mount of the source, a bind of the folder at `/workspaces/<folder>` by default.
    pub workspace_mount: Mount,
    /// The user tools and the Brood Server run as; the container's user where none is set.
    pub remote_user: Option<String>,
    /// The user the container runs as; the image's user where none is set.
    pub container_user: Option<String>,
    pub container_env: BTreeMap<String, String>,
    /// The environment of the processes Brood starts; `None` unsets a variable.
    pub remote_env: BTreeMap<String, Option<String>>,
    pub mounts: Vec<Mount>,
    /// What the run arguments of the named list ask of the container
    /// (API-run-args-named-or-refused).
    pub run_args: RunArgs,
    /// The Features to install into the image (API-definition-subset-grown-by-adrs §8).
    pub features: Vec<Feature>,
    /// The repositories, in lower case, `overrideFeatureInstallOrder` puts first (§13).
    pub override_order: Vec<String>,
    /// The lockfile beside the Definition, where one lies there and it names Features (§10).
    pub lock: Option<Lock>,
    /// The lifecycle commands (SEC-lifecycle-and-host-commands).
    pub lifecycle: Lifecycle,
    /// The ports served on the host's loopback (API-daemon-exposes-app-ports §1).
    pub forward_ports: Vec<u16>,
    /// How each port is forwarded (API-daemon-exposes-app-ports §1).
    pub ports_attributes: PortsAttributes,
    /// The ports of `appPort`, forwarded as `forwardPorts` (API-daemon-exposes-app-ports §13).
    pub app_ports: Vec<AppPort>,
    /// What `customizations.brood` asks: the host's ports and display
    /// (SEC-host-ports-allowed-per-start §3, SEC-host-display-only-where-asked §1).
    pub brood: BroodCustomizations,
    /// The CPUs and memory `hostRequirements` asks of the host
    /// (API-host-requirements-checked-not-enforced §1).
    pub host_requirements: HostRequirements,
    /// The names of the host's variables it reads by `${localEnv:...}`, each once and in order, but
    /// for one that stands only in the source of a mount of a host path, and one that the host
    /// command alone reads (SEC-host-access-asked-each-start §3).
    pub host_variables: Vec<String>,
    /// Those of them that a start fills in anew for a container that exists already.
    pub variables_at_start: VariablesAtStart,
    /// The properties of `NOT_ACTED_ON` the Definition sets, in the order of that list (§14),
    /// then the keys of `hostRequirements` Brood does not check, then the relabel options of its
    /// mounts (SEC-selinux-off-and-no-relabel §10), then each `--security-opt` of `runArgs`
    /// (API-run-args-named-or-refused §8). `brood-core` adds the mounts of the engine's socket
    /// it leaves out (SEC-engine-socket-kept-out §2).
    pub not_acted_on: Vec<String>,
}

/// The host's variables that a start reads for a container that exists already, where everything
/// else stays as the container was made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VariablesAtStart {
    /// Those of the folder and the user, which each start uses.
    pub always: Vec<String>,
    /// Those of the create commands.
    pub create: Vec<String>,
    /// Those of the start command.
    pub start: Vec<String>,
}

/// Why a Definition could not be read.
#[derive(Debug)]
pub enum DefinitionError {
    /// No Definition lies in the folder; holds the paths tried.
    NotFound(Vec<PathBuf>),
    /// The folder or file could not be read.
    Io(PathBuf, std::io::Error),
    /// The file is not JSON, even with comments and trailing commas allowed.
    Parse(PathBuf, String),
    /// The Definition holds properties Brood does not interpret, by name.
    Unsupported(PathBuf, Vec<String>),
    /// A property holds a value Brood cannot use.
    Invalid { property: String, message: String },
    /// A variable Brood does not interpret.
    UnknownVariable(String),
    /// `${containerEnv:...}` outside `remoteEnv` (API-container-env-in-remote-env §1).
    OnlyInRemoteEnv(String),
    /// `${localWorkspaceFolder}` in the Definition of a clone in a volume, which no host folder
    /// holds (ARC-git-urls-cloned-by-helper §5).
    NoLocalFolder,
}

impl fmt::Display for DefinitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(tried) => {
                let tried: Vec<String> = tried.iter().map(|p| p.display().to_string()).collect();
                write!(
                    f,
                    "no devcontainer.json found; tried {}",
                    tried.join(" and ")
                )
            }
            Self::Io(path, e) => write!(f, "{}: {e}", path.display()),
            Self::Parse(path, e) => {
                write!(f, "{} is no valid devcontainer.json: {e}", path.display())
            }
            Self::Unsupported(path, properties) => write!(
                f,
                "{} uses properties brood does not interpret yet: {}; remove them, or start the \
                 container another way",
                path.display(),
                properties.join(", ")
            ),
            Self::Invalid { property, message } => write!(f, "{property}: {message}"),
            Self::NoLocalFolder => write!(
                f,
                "the variable ${{localWorkspaceFolder}} has no value for a clone in the volume, \
                 which no host folder holds; remove it, or clone into a host folder with --into"
            ),
            Self::UnknownVariable(variable) => {
                write!(f, "the variable {variable} is not interpreted by brood")
            }
            Self::OnlyInRemoteEnv(variable) => write!(
                f,
                "the variable {variable} stands only in remoteEnv, whose processes take it from \
                 the container"
            ),
        }
    }
}

impl std::error::Error for DefinitionError {}

/// The Definition file of `folder`, the first of `LOCATIONS` that exists.
pub fn find(folder: &Path) -> Result<PathBuf, DefinitionError> {
    let tried: Vec<PathBuf> = LOCATIONS.iter().map(|l| folder.join(l)).collect();
    tried
        .iter()
        .find(|p| p.is_file())
        .cloned()
        .ok_or(DefinitionError::NotFound(tried))
}

/// Finds and resolves the Definition of `folder`, with `env` for `${localEnv:...}`.
pub fn read(
    folder: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Definition, DefinitionError> {
    read_files(folder)?.resolve(env)
}

/// The files of a Definition as they were read from its folder, not resolved yet: so that a
/// caller may read them where it bounds a read in time, and resolve them where its environment
/// lies.
#[derive(Debug)]
pub struct Files {
    folder: PathBuf,
    file: PathBuf,
    text: String,
    /// The lockfile beside the Definition, where one lies there, and its text.
    lock: Option<(PathBuf, std::io::Result<String>)>,
}

/// Finds the Definition of `folder` and reads it and its lockfile.
pub fn read_files(folder: &Path) -> Result<Files, DefinitionError> {
    let folder =
        std::fs::canonicalize(folder).map_err(|e| DefinitionError::Io(folder.into(), e))?;
    let file = find(&folder)?;
    let text = std::fs::read_to_string(&file).map_err(|e| DefinitionError::Io(file.clone(), e))?;
    let lock = lock_path(&file);
    let lock = lock.is_file().then(|| {
        let text = std::fs::read_to_string(&lock);
        (lock, text)
    });
    Ok(Files {
        folder,
        file,
        text,
        lock,
    })
}

impl Files {
    /// The Definition file.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The Definition of these files, with `env` for `${localEnv:...}`. Its lockfile counts only
    /// where it names Features.
    pub fn resolve(
        self,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Definition, DefinitionError> {
        let mut definition = resolve(&self.folder, &self.file, &self.text, env)?;
        if let (false, Some((lock, text))) = (definition.features.is_empty(), self.lock) {
            let text = text.map_err(|e| DefinitionError::Io(lock.clone(), e))?;
            apply_lock(&mut definition, &lock, &text)?;
        }
        Ok(definition)
    }
}

/// Takes the digest of each Feature from the lockfile `text`, read from `file`, where it pins
/// one (API-definition-subset-grown-by-adrs §10).
pub fn apply_lock(
    definition: &mut Definition,
    file: &Path,
    text: &str,
) -> Result<(), DefinitionError> {
    for feature in &mut definition.features {
        feature.locked = locked_digest(file, text, &feature.reference)?;
    }
    definition.lock = Some(Lock {
        file: file.into(),
        text: text.into(),
    });
    Ok(())
}

/// Where the source of a Definition lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin<'a> {
    /// A folder on the host, an absolute path.
    Folder(&'a Path),
    /// The subfolder `name` of the volume `volume` (ARC-git-urls-cloned-by-helper §5, §6).
    Volume { volume: &'a str, name: &'a str },
}

/// Resolves the text of a Definition that lies at `file`, for the source folder `folder`, an
/// absolute path.
pub fn resolve(
    folder: &Path,
    file: &Path,
    text: &str,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Definition, DefinitionError> {
    resolve_from(Origin::Folder(folder), file, text, env)
}

/// Resolves the text of a Definition that lies at `file`, a name for messages, for a source at
/// `origin`.
pub fn resolve_from(
    origin: Origin<'_>,
    file: &Path,
    text: &str,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Definition, DefinitionError> {
    let value: Value = serde_json::from_str(&jsonc::strip(text))
        .map_err(|e| DefinitionError::Parse(file.into(), e.to_string()))?;
    let Value::Object(object) = value else {
        return Err(DefinitionError::Parse(
            file.into(),
            "the top level is no object".into(),
        ));
    };
    let unsupported: Vec<String> = object
        .keys()
        .filter(|k| {
            let k = k.as_str();
            !SUBSET.contains(&k) && !IGNORED.contains(&k) && !NOT_ACTED_ON.contains(&k)
        })
        .cloned()
        .collect();
    // The older names of a Dockerfile's build, which `build` holds now
    // (ARC-images-built-from-dockerfile §1).
    for older in ["dockerFile", "context"] {
        if unsupported.iter().any(|p| p == older) {
            return Err(invalid(
                older,
                "brood reads a Dockerfile's build from build.dockerfile and build.context; move \
                 it there",
            ));
        }
    }
    if !unsupported.is_empty() {
        return Err(DefinitionError::Unsupported(file.into(), unsupported));
    }

    let (local_folder, local_basename) = match origin {
        Origin::Folder(folder) => (
            Some(folder.display().to_string()),
            folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
        Origin::Volume { name, .. } => (None, name.to_string()),
    };
    let mut vars = Variables {
        local_folder: local_folder.as_deref(),
        local_basename: &local_basename,
        container_folder: None,
        env,
    };
    let default_folder = format!("/workspaces/{local_basename}");
    let host_variables = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let note = |text: &str| {
        host_variables
            .borrow_mut()
            .extend(vars::host_variables(text))
    };
    let workspace_folder = match string(&object, "workspaceFolder")? {
        Some(text) => {
            note(&text);
            vars.substitute(&text)?
        }
        None => default_folder.clone(),
    };
    vars.container_folder = Some(&workspace_folder);
    let unnoted = |text: &str| vars.substitute(text);
    let sub = |text: &str| {
        note(text);
        unnoted(text)
    };
    // The variables of a mount: those of a source that is a host path are seen in it. One whose
    // value holds a comma may name more than the source.
    let note_mount = |mount: &Mount, sources: &[&str], rest: &[&str]| {
        rest.iter().for_each(|text| note(text));
        for text in sources {
            let seen = mount.host_path().is_some()
                && unnoted(text).is_ok_and(|source| !source.contains(','));
            if !seen {
                note(text);
            }
        }
    };

    // The relabel options of the mounts (SEC-selinux-off-and-no-relabel §10).
    let mut relabels = Vec::new();
    let workspace_mount = match string(&object, "workspaceMount")? {
        Some(text) => {
            let (mount, relabel) = Mount::parse(&unnoted(&text)?, "workspaceMount")?;
            let (sources, rest) = Mount::split_source(&text);
            note_mount(&mount, &sources, &rest);
            relabels.extend(relabel);
            mount
        }
        None => match origin {
            Origin::Folder(folder) => Mount {
                kind: MountKind::Bind,
                source: Some(folder.display().to_string()),
                target: default_folder,
                read_only: false,
                subpath: None,
                tmpfs: Default::default(),
            },
            // Only its own subfolder: no Workspace sees another one's clone.
            Origin::Volume { volume, name } => Mount {
                kind: MountKind::Volume,
                source: Some(volume.to_string()),
                target: default_folder,
                read_only: false,
                subpath: Some(name.to_string()),
                tmpfs: Default::default(),
            },
        },
    };
    let build = object
        .get("build")
        .map(|value| build::read(value, file, &sub))
        .transpose()?;
    let image = match (string(&object, "image")?, &build) {
        (Some(_), Some(_)) => {
            return Err(invalid(
                "build",
                "a Definition names an image or a build, not both",
            ));
        }
        (Some(image), None) => image,
        (None, Some(_)) => String::new(),
        (None, None) => {
            return Err(invalid(
                "image",
                "brood starts only a Definition with an image or a build",
            ));
        }
    };

    let mut container_env = BTreeMap::new();
    for (key, value) in object_of(&object, "containerEnv")? {
        let text = value
            .as_str()
            .ok_or_else(|| invalid("containerEnv", &format!("'{key}' is no string")))?;
        container_env.insert(key.clone(), sub(text)?);
    }
    let mut remote_env = BTreeMap::new();
    for (key, value) in object_of(&object, "remoteEnv")? {
        let text = match value {
            Value::Null => None,
            Value::String(text) => {
                note(&text);
                Some(vars.substitute_remote(&text)?)
            }
            _ => {
                return Err(invalid(
                    "remoteEnv",
                    &format!("'{key}' is neither a string nor null"),
                ));
            }
        };
        remote_env.insert(key.clone(), text);
    }
    let mut mounts = Vec::new();
    if let Some(list) = object.get("mounts") {
        let list = list
            .as_array()
            .ok_or_else(|| invalid("mounts", "is no array"))?;
        for entry in list {
            mounts.push(match entry {
                Value::String(text) => {
                    let (mount, relabel) = Mount::parse(&unnoted(text)?, "mounts")?;
                    let (sources, rest) = Mount::split_source(text);
                    note_mount(&mount, &sources, &rest);
                    relabels.extend(relabel);
                    mount
                }
                Value::Object(map) => {
                    let mount = Mount::from_object(map, "mounts", &unnoted)?;
                    let texts = |source: bool| -> Vec<&str> {
                        map.iter()
                            .filter(|(key, _)| (*key == "source") == source)
                            .filter_map(|(_, value)| value.as_str())
                            .collect()
                    };
                    note_mount(&mount, &texts(true), &texts(false));
                    mount
                }
                _ => {
                    return Err(invalid(
                        "mounts",
                        "an entry is neither a string nor an object",
                    ));
                }
            });
        }
    }

    let (run_args, args_not_applied) = run_args::read(object.get("runArgs"), &sub)?;
    let (host_requirements, not_checked) = host_requirements::read(object.get("hostRequirements"))?;

    let features = feature::parse_features(object.get("features"))?;
    let override_order = feature::parse_override(object.get("overrideFeatureInstallOrder"))?;
    let mut forward_ports = Vec::new();
    if let Some(list) = object.get("forwardPorts") {
        let list = list
            .as_array()
            .ok_or_else(|| invalid("forwardPorts", "is no array"))?;
        for entry in list {
            let port = entry
                .as_u64()
                .and_then(|p| u16::try_from(p).ok())
                .filter(|p| *p != 0)
                .ok_or_else(|| {
                    invalid(
                        "forwardPorts",
                        &format!(
                            "{entry} is no port from 1 to 65535; brood forwards only ports of the \
                             container"
                        ),
                    )
                })?;
            if !forward_ports.contains(&port) {
                forward_ports.push(port);
            }
        }
    }
    let ports_attributes = PortsAttributes::parse(&object)?;
    let app_ports = brood::app_ports(object.get("appPort"))?;
    let brood = brood::customizations(&object)?;
    // Each text of a property, as `lifecycle::parse` reads it, gives its variables.
    let read_by = |properties: &[&str]| {
        let mut names = std::collections::BTreeSet::new();
        let mut open: Vec<&Value> = properties.iter().filter_map(|p| object.get(*p)).collect();
        while let Some(value) = open.pop() {
            match value {
                Value::String(text) => names.extend(vars::host_variables(text)),
                Value::Array(list) => open.extend(list),
                Value::Object(map) => open.extend(map.values()),
                _ => {}
            }
        }
        names.into_iter().collect()
    };
    let variables_at_start = VariablesAtStart {
        always: read_by(&["workspaceFolder", "remoteUser", "containerUser"]),
        create: read_by(&["onCreateCommand", "postCreateCommand"]),
        start: read_by(&["postStartCommand"]),
    };
    let lifecycle = Lifecycle {
        initialize: lifecycle::parse(
            "initializeCommand",
            object.get("initializeCommand"),
            &unnoted,
        )?,
        on_create: lifecycle::parse("onCreateCommand", object.get("onCreateCommand"), &sub)?,
        post_create: lifecycle::parse("postCreateCommand", object.get("postCreateCommand"), &sub)?,
        post_start: lifecycle::parse("postStartCommand", object.get("postStartCommand"), &sub)?,
    };

    Ok(Definition {
        file: file.into(),
        name: string(&object, "name")?.map(|n| sub(&n)).transpose()?,
        image: sub(&image)?,
        build,
        workspace_folder: workspace_folder.clone(),
        workspace_mount,
        remote_user: string(&object, "remoteUser")?
            .map(|u| sub(&u))
            .transpose()?,
        container_user: string(&object, "containerUser")?
            .map(|u| sub(&u))
            .transpose()?,
        container_env,
        remote_env,
        mounts,
        run_args,
        features,
        override_order,
        lock: None,
        lifecycle,
        forward_ports,
        ports_attributes,
        app_ports,
        brood,
        host_requirements,
        host_variables: host_variables.take().into_iter().collect(),
        variables_at_start,
        not_acted_on: NOT_ACTED_ON
            .iter()
            .filter(|p| object.contains_key(**p))
            .map(|p| p.to_string())
            .chain(not_checked)
            .chain(relabels)
            .chain(args_not_applied)
            .collect(),
    })
}

fn invalid(property: &str, message: &str) -> DefinitionError {
    DefinitionError::Invalid {
        property: property.into(),
        message: message.into(),
    }
}

/// The string `property`, if the Definition sets it.
fn string(object: &Map<String, Value>, property: &str) -> Result<Option<String>, DefinitionError> {
    match object.get(property) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(invalid(property, "is no string")),
    }
}

/// The object `property`, empty if the Definition does not set it.
fn object_of(
    object: &Map<String, Value>,
    property: &str,
) -> Result<Map<String, Value>, DefinitionError> {
    match object.get(property) {
        None => Ok(Map::new()),
        Some(Value::Object(map)) => Ok(map.clone()),
        Some(_) => Err(invalid(property, "is no object")),
    }
}
