//! The image a Definition builds from a Dockerfile (ARC-images-built-from-dockerfile §1, §2).

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use crate::DefinitionError;

/// What the image of a Definition is built from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Build {
    /// The Dockerfile, beside the Definition's file as that file is named: a host path, or a path
    /// under the volume's name for a clone in the volume.
    pub dockerfile: PathBuf,
    /// The folder sent to the engine as the build's context, named as `dockerfile` is.
    pub context: PathBuf,
    /// The build's arguments, each substituted.
    pub args: BTreeMap<String, String>,
    /// The stage the image is, where the Dockerfile has several; its last where `None`.
    pub target: Option<String>,
}

/// The keys of `build` Brood reads; any other is refused by name (§1).
const KEYS: &[&str] = &["dockerfile", "context", "args", "target"];

/// Reads `build` of the Definition at `file`, its strings substituted by `substitute`.
pub(crate) fn read(
    value: &Value,
    file: &Path,
    substitute: &dyn Fn(&str) -> Result<String, DefinitionError>,
) -> Result<Build, DefinitionError> {
    let invalid = |message: String| DefinitionError::Invalid {
        property: "build".into(),
        message,
    };
    let Value::Object(object) = value else {
        return Err(invalid("is no object".into()));
    };
    if let Some(key) = object.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(invalid(format!(
            "the key '{key}' is not interpreted by brood; it reads {}",
            KEYS.join(" and ")
        )));
    }
    let text = |key: &str| -> Result<Option<String>, DefinitionError> {
        match object.get(key) {
            None => Ok(None),
            Some(Value::String(text)) => substitute(text).map(Some),
            Some(_) => Err(invalid(format!("'{key}' is no string"))),
        }
    };
    let beside = file.parent().unwrap_or(Path::new(""));
    let dockerfile = text("dockerfile")?
        .filter(|d| !d.is_empty())
        .ok_or_else(|| invalid("names no dockerfile".into()))?;
    let context = text("context")?.unwrap_or_else(|| ".".into());
    let mut args = BTreeMap::new();
    match object.get("args") {
        None => {}
        Some(Value::Object(map)) => {
            for (name, value) in map {
                let value = value
                    .as_str()
                    .ok_or_else(|| invalid(format!("the argument '{name}' is no string")))?;
                args.insert(name.clone(), substitute(value)?);
            }
        }
        Some(_) => return Err(invalid("'args' is no object".into())),
    }
    Ok(Build {
        dockerfile: normal(&beside.join(dockerfile)),
        context: normal(&beside.join(context)),
        args,
        target: text("target")?.filter(|t| !t.is_empty()),
    })
}

/// `path` with each `.` left out and each `..` taking away the name before it, without asking
/// the file system: a path in the volume has no file on the host.
pub fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_made_normal_without_the_file_system() {
        assert_eq!(
            normal(Path::new("/src/a/.devcontainer/../Dockerfile")),
            PathBuf::from("/src/a/Dockerfile")
        );
        assert_eq!(
            normal(Path::new("dc-projects/x/.devcontainer/.")),
            PathBuf::from("dc-projects/x/.devcontainer")
        );
    }
}
