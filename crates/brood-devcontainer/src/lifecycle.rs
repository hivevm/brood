//! The lifecycle commands of a Definition in their three forms
//! (SEC-lifecycle-and-host-commands §1, §2).

use serde_json::Value;

use crate::DefinitionError;

/// A lifecycle command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// A string, run through `/bin/sh -c`.
    Shell(String),
    /// An array, run as written without a shell.
    Exec(Vec<String>),
    /// An object, whose entries run in parallel, each by its name.
    Parallel(Vec<(String, Command)>),
}

impl Command {
    /// The argument vector of a string or an array; `None` for an object.
    pub fn argv(&self) -> Option<Vec<String>> {
        match self {
            Self::Shell(text) => Some(vec!["/bin/sh".into(), "-c".into(), text.clone()]),
            Self::Exec(argv) => Some(argv.clone()),
            Self::Parallel(_) => None,
        }
    }
}

/// On one line, for a user who decides whether it may run: what a repository wrote moves no cursor
/// and hides nothing, and no two commands read alike.
impl std::fmt::Display for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shell(text) => write!(f, "{text:?}"),
            Self::Exec(argv) => write!(f, "{argv:?}"),
            Self::Parallel(entries) => {
                write!(f, "{{")?;
                for (i, (name, command)) in entries.iter().enumerate() {
                    let before = if i == 0 { "" } else { ", " };
                    write!(f, "{before}{name:?}: {command}")?;
                }
                write!(f, "}}")
            }
        }
    }
}

/// The lifecycle commands a Definition names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lifecycle {
    /// Runs on the host before the container is created or started.
    pub initialize: Option<Command>,
    pub on_create: Option<Command>,
    pub post_create: Option<Command>,
    pub post_start: Option<Command>,
}

impl Lifecycle {
    /// The commands that run in a new container, in order, by their property.
    pub fn create(&self) -> Vec<(&'static str, Command)> {
        [
            ("onCreateCommand", &self.on_create),
            ("postCreateCommand", &self.post_create),
        ]
        .into_iter()
        .filter_map(|(name, command)| command.clone().map(|c| (name, c)))
        .collect()
    }

    /// The command that runs at each start, by its property.
    pub fn start(&self) -> Vec<(&'static str, Command)> {
        self.post_start
            .clone()
            .map(|c| ("postStartCommand", c))
            .into_iter()
            .collect()
    }
}

fn invalid(property: &str, message: &str) -> DefinitionError {
    DefinitionError::Invalid {
        property: property.into(),
        message: message.into(),
    }
}

/// A string or an array of strings, each substituted by `sub`.
fn simple(
    property: &str,
    value: &Value,
    sub: &dyn Fn(&str) -> Result<String, DefinitionError>,
) -> Result<Command, DefinitionError> {
    match value {
        Value::String(text) => Ok(Command::Shell(sub(text)?)),
        Value::Array(list) => {
            let argv = list
                .iter()
                .map(|v| {
                    v.as_str()
                        .ok_or_else(|| invalid(property, "an array entry is no string"))
                        .and_then(sub)
                })
                .collect::<Result<Vec<_>, _>>()?;
            if argv.is_empty() {
                return Err(invalid(property, "is an empty array"));
            }
            Ok(Command::Exec(argv))
        }
        _ => Err(invalid(property, "is neither a string nor an array")),
    }
}

/// The command `property` holds, in one of the three forms.
pub(crate) fn parse(
    property: &str,
    value: Option<&Value>,
    sub: &dyn Fn(&str) -> Result<String, DefinitionError>,
) -> Result<Option<Command>, DefinitionError> {
    match value {
        None => Ok(None),
        Some(Value::Object(map)) => {
            let mut entries = Vec::new();
            for (name, entry) in map {
                entries.push((
                    name.clone(),
                    simple(&format!("{property}: {name}"), entry, sub)?,
                ));
            }
            Ok(Some(Command::Parallel(entries)))
        }
        Some(value) => simple(property, value, sub).map(Some),
    }
}
