//! Features: their references in a Definition, their digests in `devcontainer-lock.json`, and
//! their own `devcontainer-feature.json` (API-devcontainer-json-subset-with-features §8 to §11).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::DefinitionError;

/// A Feature the Definition names, with the digest its lockfile pins, where it pins one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feature {
    pub reference: FeatureRef,
    /// `sha256:<hex>` from `devcontainer-lock.json` (§10).
    pub locked: Option<String>,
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

/// The Features of the property `features`: one at most, with empty options (§8).
pub(crate) fn parse_features(value: Option<&Value>) -> Result<Vec<FeatureRef>, DefinitionError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let Value::Object(map) = value else {
        return Err(DefinitionError::Invalid {
            property: "features".into(),
            message: "is no object".into(),
        });
    };
    if map.len() > 1 {
        let names: Vec<&str> = map.keys().map(String::as_str).collect();
        return Err(DefinitionError::Invalid {
            property: "features".into(),
            message: format!(
                "names {}; brood installs one Feature yet, since the order of several is not \
                 interpreted",
                names.join(", ")
            ),
        });
    }
    let mut features = Vec::new();
    for (reference, options) in map {
        let feature = FeatureRef::parse(reference)?;
        if !matches!(options, Value::Object(o) if o.is_empty()) {
            return Err(feature_error(
                reference,
                "has options, which brood does not interpret yet; write {} for its defaults",
            ));
        }
        features.push(feature);
    }
    Ok(features)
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
}

/// The properties of a Feature Brood interprets, and those it ignores (§11).
const FEATURE_INTERPRETED: &[&str] = &["id", "options", "containerEnv", "installsAfter"];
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
            !FEATURE_INTERPRETED.contains(&k.as_str()) && !FEATURE_IGNORED.contains(&k.as_str())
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
        let variable = option_variable(&name);
        if variable.is_empty()
            || variable.starts_with("_REMOTE_USER")
            || variable.starts_with("_CONTAINER_USER")
        {
            return Err(feature_error(
                reference,
                &format!("the option '{name}' has no variable name install.sh can be given"),
            ));
        }
        options.insert(variable, default);
    }
    let mut container_env = BTreeMap::new();
    for (name, value) in map_of(&object, "containerEnv", reference)? {
        let text = value.as_str().ok_or_else(|| {
            feature_error(reference, &format!("containerEnv: '{name}' is no string"))
        })?;
        container_env.insert(name, text.to_string());
    }
    Ok(FeatureMetadata {
        id,
        options,
        container_env,
    })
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
