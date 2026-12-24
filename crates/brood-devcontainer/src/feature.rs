//! Features: their references in a Definition, their digests in `devcontainer-lock.json`, and
//! their own `devcontainer-feature.json` (API-definition-subset-grown-by-adrs §8 to §11).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::{DefinitionError, Mount};

/// A Feature the Definition names or a Feature depends on, with its options and the digest its
/// lockfile pins, where it pins one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feature {
    pub reference: FeatureRef,
    /// The options by their ids, booleans as `true` and `false` (§8).
    pub options: BTreeMap<String, String>,
    /// `sha256:<hex>` from `devcontainer-lock.json` (§10).
    pub locked: Option<String>,
}

impl Feature {
    /// Whether `other` is the same Feature: the same reference with the same options (§12).
    pub fn same(&self, other: &Feature) -> bool {
        self.reference.written.to_lowercase() == other.reference.written.to_lowercase()
            && self.options == other.options
    }
}

/// A lockfile as read: where it lies, and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    pub file: PathBuf,
    pub text: String,
}

/// An OCI reference to a Feature: `<registry>/<path>` with a tag or a digest (§9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureRef {
    /// The reference as the Definition writes it, the key of the lockfile.
    pub written: String,
    /// `<registry>/<path>`, without tag or digest.
    pub repository: String,
    pub version: Version,
}

/// What a reference names in its repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Version {
    Tag(String),
    /// `sha256:<hex>`.
    Digest(String),
}

impl FeatureRef {
    /// The repository in lower case, by which `installsAfter` and `overrideFeatureInstallOrder`
    /// match a Feature (§13).
    pub fn key(&self) -> String {
        self.repository.to_lowercase()
    }

    /// Parses `text`, refusing a local Feature, a tarball URL, or anything else that is no OCI
    /// reference, by name.
    pub fn parse(text: &str) -> Result<Self, DefinitionError> {
        let refuse = |why: &str| feature_error(text, why);
        if text.starts_with("./") || text.starts_with("../") || text.starts_with('/') {
            return Err(refuse(
                "is a local Feature; brood installs Features only from an OCI registry",
            ));
        }
        if text.contains("://") {
            return Err(refuse(
                "is a URL; brood installs Features only from an OCI registry, by a reference \
                 such as ghcr.io/devcontainers/features/github-cli:1",
            ));
        }
        let (name, version) = match text.split_once('@') {
            Some((name, digest)) => {
                if !is_digest(digest) {
                    return Err(refuse("names no sha256 digest after '@'"));
                }
                (name, Version::Digest(digest.to_string()))
            }
            None => {
                let last = text.rsplit('/').next().unwrap_or(text);
                match last.rfind(':') {
                    Some(colon) => {
                        let split = text.len() - last.len() + colon;
                        (&text[..split], Version::Tag(text[split + 1..].to_string()))
                    }
                    None => (text, Version::Tag("latest".into())),
                }
            }
        };
        let segments: Vec<&str> = name.split('/').collect();
        let registry = segments[0];
        let is_registry =
            registry.contains('.') || registry.contains(':') || registry == "localhost";
        let path_ok = segments.len() >= 2
            && segments[1..].iter().all(|s| {
                !s.is_empty()
                    && s.chars().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-')
                    })
            });
        let tag_ok = match &version {
            Version::Tag(tag) => {
                !tag.is_empty()
                    && tag.len() <= 128
                    && tag
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
            }
            Version::Digest(_) => true,
        };
        if !is_registry || !path_ok || !tag_ok {
            return Err(refuse(
                "is no OCI reference; brood installs Features only from a registry, by a \
                 reference such as ghcr.io/devcontainers/features/github-cli:1",
            ));
        }
        Ok(Self {
            written: text.to_string(),
            repository: name.to_string(),
            version,
        })
    }

    /// The reference to resolve or pull: `<repository>:<tag>` or `<repository>@<digest>`.
    pub fn pullable(&self) -> String {
        match &self.version {
            Version::Tag(tag) => format!("{}:{tag}", self.repository),
            Version::Digest(digest) => format!("{}@{digest}", self.repository),
        }
    }
}

impl fmt::Display for FeatureRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

/// Whether `text` is `sha256:` and 64 lower-case hexadecimal digits.
pub fn is_digest(text: &str) -> bool {
    text.strip_prefix("sha256:").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    })
}

fn feature_error(reference: &str, message: &str) -> DefinitionError {
    DefinitionError::Invalid {
        property: format!("features: {reference}"),
        message: message.into(),
    }
}

/// The options of a Feature: an object of strings and booleans, or a string, the option
/// `version` (§8).
fn parse_options(
    reference: &str,
    value: &Value,
) -> Result<BTreeMap<String, String>, DefinitionError> {
    let mut options = BTreeMap::new();
    match value {
        Value::String(version) => {
            options.insert("version".to_string(), version.clone());
        }
        Value::Object(map) => {
            for (name, value) in map {
                let text = match value {
                    Value::String(s) => s.clone(),
                    Value::Bool(b) => b.to_string(),
                    _ => {
                        return Err(feature_error(
                            reference,
                            &format!("the option '{name}' is neither a string nor a boolean"),
                        ));
                    }
                };
                options.insert(name.clone(), text);
            }
        }
        _ => {
            return Err(feature_error(
                reference,
                "its options are neither an object nor a string",
            ));
        }
    }
    Ok(options)
}

/// The Features of an object that maps a reference to its options, as `features` and
/// `dependsOn` are (§8, §12).
fn features_of(map: &Map<String, Value>) -> Result<Vec<Feature>, DefinitionError> {
    let mut features = Vec::new();
    for (reference, options) in map {
        features.push(Feature {
            reference: FeatureRef::parse(reference)?,
            options: parse_options(reference, options)?,
            locked: None,
        });
    }
    Ok(features)
}

/// The Features of the property `features` (§8).
pub(crate) fn parse_features(value: Option<&Value>) -> Result<Vec<Feature>, DefinitionError> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Object(map)) => features_of(map),
        Some(_) => Err(DefinitionError::Invalid {
            property: "features".into(),
            message: "is no object".into(),
        }),
    }
}

/// The property `overrideFeatureInstallOrder`: references, matched by their repository (§13).
pub(crate) fn parse_override(value: Option<&Value>) -> Result<Vec<String>, DefinitionError> {
    let invalid = |message: &str| DefinitionError::Invalid {
        property: "overrideFeatureInstallOrder".into(),
        message: message.into(),
    };
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let list = value.as_array().ok_or_else(|| invalid("is no array"))?;
    list.iter()
        .map(|entry| {
            let text = entry
                .as_str()
                .ok_or_else(|| invalid("an entry is no string"))?;
            Ok(FeatureRef::parse(text)?.key())
        })
        .collect()
}

/// Where the lockfile of the Definition at `file` lies: `.devcontainer-lock.json` beside a
/// `.devcontainer.json`, `devcontainer-lock.json` otherwise.
pub fn lock_path(file: &Path) -> PathBuf {
    let hidden = file
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'));
    let name = if hidden {
        ".devcontainer-lock.json"
    } else {
        "devcontainer-lock.json"
    };
    file.with_file_name(name)
}

/// The digest the lockfile `text`, read from `file`, pins for `reference`, by its key in lower
/// case (§10).
pub fn locked_digest(
    file: &Path,
    text: &str,
    reference: &FeatureRef,
) -> Result<Option<String>, DefinitionError> {
    let lock: Value = serde_json::from_str(&crate::jsonc::strip(text))
        .map_err(|e| DefinitionError::Parse(file.into(), e.to_string()))?;
    let Some(entries) = lock.get("features").and_then(Value::as_object) else {
        return Ok(None);
    };
    let key = reference.written.to_lowercase();
    let Some(entry) = entries
        .iter()
        .find(|(k, _)| k.to_lowercase() == key)
        .map(|(_, v)| v)
    else {
        return Ok(None);
    };
    let invalid = |message: &str| DefinitionError::Invalid {
        property: format!("{}: {}", file.display(), reference.written),
        message: message.into(),
    };
    let resolved = entry
        .get("resolved")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("has no 'resolved'"))?;
    let (repository, digest) = resolved
        .split_once('@')
        .filter(|(_, d)| is_digest(d))
        .ok_or_else(|| invalid("'resolved' names no sha256 digest"))?;
    if repository.to_lowercase() != reference.repository.to_lowercase() {
        return Err(invalid(&format!(
            "'resolved' names {repository}, not the Feature's repository"
        )));
    }
    Ok(Some(digest.to_string()))
}

/// What Brood takes from a Feature's `devcontainer-feature.json` (§11).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeatureMetadata {
    pub id: String,
    /// The defaults of its options, by the name of the variable `install.sh` reads.
    pub options: BTreeMap<String, String>,
    pub container_env: BTreeMap<String, String>,
    /// The mounts the Workspace's container gets.
    pub mounts: Vec<Mount>,
    /// The Features it depends on, with their options (§12).
    pub depends_on: Vec<Feature>,
    /// The repositories, in lower case, it installs after where they are present (§13).
    pub installs_after: Vec<String>,
    /// What it asks for that Brood accepts and does not apply, such as `capAdd SYS_PTRACE`.
    pub not_applied: Vec<String>,
}

/// The properties of a Feature Brood interprets, accepts without applying, and ignores (§11).
const FEATURE_INTERPRETED: &[&str] = &[
    "id",
    "options",
    "containerEnv",
    "mounts",
    "dependsOn",
    "installsAfter",
];
const FEATURE_NOT_APPLIED: &[&str] = &["capAdd", "securityOpt"];
const FEATURE_IGNORED: &[&str] = &[
    "version",
    "name",
    "description",
    "documentationURL",
    "licenseURL",
    "keywords",
    "customizations",
    "deprecated",
    "legacyIds",
    "$schema",
];

/// Reads the `devcontainer-feature.json` of the Feature `reference`, refusing a property Brood
/// does not interpret by the Feature and the property.
pub fn parse_metadata(reference: &str, text: &str) -> Result<FeatureMetadata, DefinitionError> {
    let file = PathBuf::from(format!("{reference}: devcontainer-feature.json"));
    let value: Value = serde_json::from_str(&crate::jsonc::strip(text))
        .map_err(|e| DefinitionError::Parse(file.clone(), e.to_string()))?;
    let Value::Object(object) = value else {
        return Err(DefinitionError::Parse(
            file,
            "the top level is no object".into(),
        ));
    };
    let unsupported: Vec<String> = object
        .keys()
        .filter(|k| {
            let k = k.as_str();
            !FEATURE_INTERPRETED.contains(&k)
                && !FEATURE_NOT_APPLIED.contains(&k)
                && !FEATURE_IGNORED.contains(&k)
        })
        .cloned()
        .collect();
    if !unsupported.is_empty() {
        return Err(feature_error(
            reference,
            &format!(
                "asks for {}, which brood does not interpret yet",
                unsupported.join(", ")
            ),
        ));
    }
    let id = object
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| feature_error(reference, "its devcontainer-feature.json has no id"))?
        .to_string();
    let mut options = BTreeMap::new();
    for (name, option) in map_of(&object, "options", reference)? {
        let default = match option.get("default") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(Value::Bool(b)) => b.to_string(),
            Some(Value::Number(n)) => n.to_string(),
            Some(_) => {
                return Err(feature_error(
                    reference,
                    &format!("the default of the option '{name}' is no string or boolean"),
                ));
            }
        };
        options.insert(checked_variable(reference, &name)?, default);
    }
    let mut container_env = BTreeMap::new();
    for (name, value) in map_of(&object, "containerEnv", reference)? {
        let text = value.as_str().ok_or_else(|| {
            feature_error(reference, &format!("containerEnv: '{name}' is no string"))
        })?;
        container_env.insert(name, text.to_string());
    }
    let mut mounts = Vec::new();
    let mut not_applied = Vec::new();
    if let Some(list) = object.get("mounts") {
        let list = list
            .as_array()
            .ok_or_else(|| feature_error(reference, "mounts is no array"))?;
        let property = format!("features: {reference}: mounts");
        let no_variable = |text: &str| {
            if text.contains("${") {
                Err(feature_error(
                    reference,
                    &format!("mounts: '{text}' holds a variable, which brood does not substitute"),
                ))
            } else {
                Ok(text.to_string())
            }
        };
        for entry in list {
            let mount = match entry {
                Value::String(text) => {
                    let (mount, relabel) = Mount::parse(&no_variable(text)?, &property)?;
                    not_applied.extend(relabel);
                    mount
                }
                Value::Object(map) => Mount::from_object(map, &property, &no_variable)?,
                _ => {
                    return Err(feature_error(
                        reference,
                        "mounts: an entry is neither a string nor an object",
                    ));
                }
            };
            // A Feature mounts no host path, by a bind or by a volume whose source is an absolute
            // path: it could reach the engine's socket (Q-1) or the home, and no file the user
            // reads names it. It is merged after the home's rule judged the Definition.
            if let Some(path) = mount.host_path() {
                return Err(feature_error(
                    reference,
                    &format!(
                        "mounts: mounts the host path {}; brood takes from a Feature only named \
                         volumes and tmpfs mounts",
                        path.display()
                    ),
                ));
            }
            mounts.push(mount);
        }
    }
    let depends_on = features_of(&map_of(&object, "dependsOn", reference)?)?;
    let mut installs_after = Vec::new();
    if let Some(list) = object.get("installsAfter") {
        for entry in list
            .as_array()
            .ok_or_else(|| feature_error(reference, "installsAfter is no array"))?
        {
            let text = entry
                .as_str()
                .ok_or_else(|| feature_error(reference, "installsAfter: an entry is no string"))?;
            installs_after.push(FeatureRef::parse(text)?.key());
        }
    }
    for property in FEATURE_NOT_APPLIED {
        if let Some(value) = object.get(*property) {
            let values: Vec<String> = match value {
                Value::Array(list) => list
                    .iter()
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), String::from))
                    .collect(),
                other => vec![other.to_string()],
            };
            not_applied.push(format!("{property} {}", values.join(" ")));
        }
    }
    Ok(FeatureMetadata {
        id,
        options,
        container_env,
        mounts,
        depends_on,
        installs_after,
        not_applied,
    })
}

/// The variable of the option `name`, refused where it is empty or would replace a variable the
/// specification passes.
fn checked_variable(reference: &str, name: &str) -> Result<String, DefinitionError> {
    let variable = option_variable(name);
    if variable.is_empty()
        || variable == "_"
        || variable.starts_with("_REMOTE_USER")
        || variable.starts_with("_CONTAINER_USER")
    {
        return Err(feature_error(
            reference,
            &format!("the option '{name}' has no variable name install.sh can be given"),
        ));
    }
    Ok(variable)
}

/// The variables `install.sh` of a Feature with `metadata` gets for the options `chosen`: each
/// default, replaced where `chosen` names its option (§8).
pub fn option_variables(
    reference: &str,
    metadata: &FeatureMetadata,
    chosen: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, DefinitionError> {
    let mut variables = metadata.options.clone();
    for (name, value) in chosen {
        variables.insert(checked_variable(reference, name)?, value.clone());
    }
    Ok(variables)
}

/// The order in which Features install, as indexes into `features`, each with its metadata
/// (§13): in rounds, a round holding each Feature whose dependencies are installed and whose
/// `installsAfter` are installed or not present; within a round, the Features
/// `override_order` names first, in its order, then the others by reference.
pub fn install_order(
    features: &[(Feature, FeatureMetadata)],
    override_order: &[String],
) -> Result<Vec<usize>, DefinitionError> {
    let present: Vec<String> = features.iter().map(|(f, _)| f.reference.key()).collect();
    let mut done = vec![false; features.len()];
    let mut order = Vec::new();
    while order.len() < features.len() {
        let installed = |key: &str, done: &[bool]| {
            features
                .iter()
                .zip(done)
                .filter(|((f, _), _)| f.reference.key() == key)
                .all(|(_, d)| *d)
        };
        let mut round: Vec<usize> = (0..features.len())
            .filter(|&i| !done[i])
            .filter(|&i| {
                let (_, meta) = &features[i];
                meta.depends_on.iter().all(|dep| {
                    features
                        .iter()
                        .zip(&done)
                        .any(|((f, _), d)| *d && f.same(dep))
                }) && meta
                    .installs_after
                    .iter()
                    .all(|key| !present.contains(key) || installed(key, &done))
            })
            .collect();
        if round.is_empty() {
            let left: Vec<&str> = (0..features.len())
                .filter(|&i| !done[i])
                .map(|i| features[i].0.reference.written.as_str())
                .collect();
            return Err(DefinitionError::Invalid {
                property: "features".into(),
                message: format!("{} depend on each other in a cycle", left.join(", ")),
            });
        }
        let rank = |i: usize| {
            let key = features[i].0.reference.key();
            override_order
                .iter()
                .position(|o| *o == key)
                .unwrap_or(usize::MAX)
        };
        round.sort_by(|&a, &b| {
            rank(a).cmp(&rank(b)).then_with(|| {
                features[a]
                    .0
                    .reference
                    .written
                    .cmp(&features[b].0.reference.written)
            })
        });
        // As the specification's `roundPriority`: where the override names Features of the
        // round, only those of the highest priority install now, and the rest wait.
        let best = round.iter().map(|&i| rank(i)).min().unwrap_or(usize::MAX);
        for i in round.into_iter().filter(|&i| rank(i) == best) {
            done[i] = true;
            order.push(i);
        }
    }
    Ok(order)
}

fn map_of(
    object: &Map<String, Value>,
    property: &str,
    reference: &str,
) -> Result<Map<String, Value>, DefinitionError> {
    match object.get(property) {
        None => Ok(Map::new()),
        Some(Value::Object(map)) => Ok(map.clone()),
        Some(_) => Err(feature_error(
            reference,
            &format!("{property} is no object"),
        )),
    }
}

/// The variable an option reaches `install.sh` as: its id with each character outside `\w`
/// replaced by `_`, leading digits and underscores replaced by one `_`, in upper case, as the
/// specification gives it.
pub fn option_variable(id: &str) -> String {
    let replaced: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = replaced.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_');
    let name = if trimmed.len() < replaced.len() {
        format!("_{trimmed}")
    } else {
        replaced
    };
    name.to_uppercase()
}
