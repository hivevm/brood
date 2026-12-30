//! The subset of VS Code's `.vscode/tasks.json` and `.vscode/launch.json` that Brood runs
//! (API-vscode-runs-with-guessed-uri §1, §2, §4, §5, §6). It reads the files and substitutes their
//! variables; `brood-api` runs what they describe.

use serde_json::{Map, Value};

use crate::vars::{Piece, pieces};

/// Where the files lie in a Workspace's folder.
pub const TASKS_FILE: &str = ".vscode/tasks.json";
pub const LAUNCH_FILE: &str = ".vscode/launch.json";

/// A task of `tasks.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub label: String,
    pub kind: TaskKind,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
    pub depends_on: Vec<String>,
    /// `dependsOrder` is `sequence`: the dependencies run one after another.
    pub in_sequence: bool,
    /// `isBackground`: it runs on, and is ready once `ends_pattern` matches a line.
    pub background: bool,
    /// The problem matcher's `background.endsPattern`.
    pub ends_pattern: Option<String>,
}

/// What a task runs (§2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskKind {
    /// A command line in the login shell, with its arguments quoted.
    Shell { command: String, args: Vec<String> },
    /// A program with its arguments.
    Process { command: String, args: Vec<String> },
    /// `cargo <command> <args>`.
    Cargo { command: String, args: Vec<String> },
    /// `npm run <script>`.
    Npm { script: String },
    /// Nothing of its own: a task that only gathers what it depends on.
    Nothing,
    /// A type a VS Code extension runs, such as `gradle`, which Brood names and does not run.
    Extension(String),
}

/// A configuration of `launch.json` (§4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub name: String,
    /// Its `type`, as written.
    pub kind_name: String,
    pub kind: LaunchKind,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
    pub pre_launch_task: Option<String>,
    pub server_ready: Option<ServerReady>,
}

impl Task {
    /// The texts whose variables a run of the task substitutes (§6), in the order it reads them.
    pub fn texts(&self) -> Vec<&str> {
        let mut texts: Vec<&str> = match &self.kind {
            TaskKind::Shell { command, args }
            | TaskKind::Process { command, args }
            | TaskKind::Cargo { command, args } => std::iter::once(command)
                .chain(args)
                .map(String::as_str)
                .collect(),
            TaskKind::Npm { script } => vec![script],
            TaskKind::Nothing | TaskKind::Extension(_) => Vec::new(),
        };
        texts.extend(self.cwd.as_deref());
        texts.extend(self.env.iter().map(|(_, value)| value.as_str()));
        texts
    }
}

impl Launch {
    /// The texts whose variables a launch of the configuration substitutes (§6), without those of
    /// its `preLaunchTask`. The `uriFormat` of a `serverReadyAction` is among them only where the
    /// action opens the host's browser (§5).
    pub fn texts(&self) -> Vec<&str> {
        let mut texts: Vec<&str> = match &self.kind {
            LaunchKind::Cargo { args, .. } => args.iter().map(String::as_str).collect(),
            LaunchKind::Program(text) | LaunchKind::Command(text) | LaunchKind::Url(text) => {
                vec![text]
            }
            LaunchKind::NotRun => Vec::new(),
        };
        texts.extend(self.args.iter().map(String::as_str));
        texts.extend(self.cwd.as_deref());
        texts.extend(self.env.iter().map(|(_, value)| value.as_str()));
        texts.extend(
            self.server_ready
                .iter()
                .filter(|ready| ready.opens)
                .filter_map(|ready| ready.uri_format.as_deref()),
        );
        texts
    }
}

/// What a configuration runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchKind {
    /// `lldb` with `cargo`: the build's arguments, and the filter of the executable it reports.
    Cargo {
        args: Vec<String>,
        name: Option<String>,
        kind: Option<String>,
    },
    /// A program, as `lldb` with `program` names it.
    Program(String),
    /// A command line, as `node-terminal` runs it.
    Command(String),
    /// A URL for the host's browser, as `chrome` and `msedge` open it.
    Url(String),
    /// A type Brood does not run: only its `preLaunchTask` runs.
    NotRun,
}

/// `serverReadyAction` (§5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerReady {
    pub pattern: String,
    /// `None` where it is unset: a captured port then opens `http://localhost:%s`, and any other
    /// capture opens as it stands, as VS Code guesses it.
    pub uri_format: Option<String>,
    /// `openExternally` or `debugWithChrome` open the URL; `false` for `startDebugging`.
    pub opens: bool,
    pub action: String,
}

/// A `compounds` entry: configurations launched together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compound {
    pub name: String,
    pub configurations: Vec<String>,
}

/// An entry of `inputs`, which `${input:id}` asks of the user (§6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub id: String,
    pub description: String,
    pub default: Option<String>,
    /// The choices of a `pickString`; empty for a `promptString`.
    pub options: Vec<String>,
    pub password: bool,
}

/// What the two files hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Runnables {
    pub tasks: Vec<Task>,
    pub launches: Vec<Launch>,
    pub compounds: Vec<Compound>,
    pub inputs: Vec<Input>,
}

fn parse(file: &str, text: &str) -> Result<Map<String, Value>, String> {
    let value: Value = serde_json::from_str(&crate::jsonc::strip(text))
        .map_err(|e| format!("{file} is no JSON: {e}"))?;
    match value {
        Value::Object(object) => Ok(object),
        _ => Err(format!("{file} is no object")),
    }
}

/// `entry` with the keys of its `linux` block over its own, as VS Code reads it on Linux.
fn on_linux(entry: &Map<String, Value>) -> Map<String, Value> {
    let mut merged = entry.clone();
    if let Some(Value::Object(linux)) = entry.get("linux") {
        for (k, v) in linux {
            merged.insert(k.clone(), v.clone());
        }
    }
    merged
}

fn strings(value: Option<&Value>, what: &str) -> Result<Vec<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(s)) => Ok(vec![s.clone()]),
        Some(Value::Array(list)) => list
            .iter()
            .map(|v| match v {
                Value::String(s) => Ok(s.clone()),
                // VS Code quotes an argument given as `{ value, quoting }`; Brood takes its value.
                Value::Object(o) => o
                    .get("value")
                    .and_then(Value::as_str)
                    .map(String::from)
                    .ok_or_else(|| format!("{what} holds {v}, which is no string")),
                other => Err(format!("{what} holds {other}, which is no string")),
            })
            .collect(),
        Some(other) => Err(format!("{what} {other} is neither a string nor a list")),
    }
}

fn text(object: &Map<String, Value>, key: &str, what: &str) -> Result<Option<String>, String> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(other) => Err(format!("{what}: {key} {other} is no string")),
    }
}

fn env(object: &Map<String, Value>, what: &str) -> Result<Vec<(String, String)>, String> {
    match object.get("env") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Object(map)) => map
            .iter()
            .map(|(k, v)| match v {
                Value::String(s) => Ok((k.clone(), s.clone())),
                other => Err(format!("{what}: env {k} {other} is no string")),
            })
            .collect(),
        Some(other) => Err(format!("{what}: env {other} is no object")),
    }
}

fn inputs(object: &Map<String, Value>, file: &str) -> Result<Vec<Input>, String> {
    let Some(list) = object.get("inputs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut read = Vec::new();
    for entry in list {
        let entry = entry
            .as_object()
            .ok_or_else(|| format!("{file}: an input is no object"))?;
        let id =
            text(entry, "id", "an input")?.ok_or_else(|| format!("{file}: an input has no id"))?;
        let what = format!("{file}: input {id}");
        let kind = text(entry, "type", &what)?.unwrap_or_default();
        let options = match kind.as_str() {
            "promptString" => Vec::new(),
            "pickString" => {
                let list = entry
                    .get("options")
                    .and_then(Value::as_array)
                    .ok_or_else(|| format!("{what}: pickString has no options"))?;
                list.iter()
                    .map(|o| {
                        o.as_str()
                            .map(String::from)
                            .or_else(|| o.get("value").and_then(Value::as_str).map(String::from))
                            .ok_or_else(|| format!("{what}: an option {o} is no string"))
                    })
                    .collect::<Result<_, _>>()?
            }
            other => {
                return Err(format!(
                    "{what} is of type '{other}'; brood asks promptString and pickString"
                ));
            }
        };
        read.push(Input {
            id,
            description: text(entry, "description", &what)?.unwrap_or_default(),
            default: text(entry, "default", &what)?,
            options,
            password: entry.get("password").and_then(Value::as_bool) == Some(true),
        });
    }
    Ok(read)
}

/// Reads `tasks.json`, where its text is given.
pub fn read_tasks(content: &str) -> Result<(Vec<Task>, Vec<Input>), String> {
    let file = TASKS_FILE;
    let object = parse(file, content)?;
    let mut tasks = Vec::new();
    for entry in object
        .get("tasks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let entry = &on_linux(
            entry
                .as_object()
                .ok_or_else(|| format!("{file}: a task is no object"))?,
        );
        let kind_name = text(entry, "type", "a task")?.unwrap_or_else(|| "process".into());
        let label = text(entry, "label", "a task")?;
        let what = format!(
            "{file}: task {}",
            label.clone().unwrap_or_else(|| kind_name.clone())
        );
        let command = text(entry, "command", &what)?;
        let args = strings(entry.get("args"), &format!("{what}: args"))?;
        let gathers = command.is_none() && entry.get("dependsOn").is_some();
        let (kind, default_label) = match kind_name.as_str() {
            // A task that names what it depends on and no command of its own.
            _ if gathers => (TaskKind::Nothing, None),
            "shell" | "process" => {
                let command = command.ok_or_else(|| format!("{what} has no command"))?;
                let kind = if kind_name == "shell" {
                    TaskKind::Shell { command, args }
                } else {
                    TaskKind::Process { command, args }
                };
                (kind, None)
            }
            "cargo" => {
                let command = command.ok_or_else(|| format!("{what} has no command"))?;
                let label = format!("cargo: {command}");
                (TaskKind::Cargo { command, args }, Some(label))
            }
            "npm" => {
                let script =
                    text(entry, "script", &what)?.ok_or_else(|| format!("{what} has no script"))?;
                let label = format!("npm: {script}");
                (TaskKind::Npm { script }, Some(label))
            }
            // A task of another extension's type is listed, and named where it would run.
            other => (TaskKind::Extension(other.to_string()), None),
        };
        let Some(label) = label.or(default_label) else {
            return Err(format!("{what} has no label"));
        };
        let options = entry.get("options").and_then(Value::as_object);
        let (cwd, task_env) = match options {
            Some(options) => (text(options, "cwd", &what)?, env(options, &what)?),
            None => (None, Vec::new()),
        };
        let depends_on = strings(entry.get("dependsOn"), &format!("{what}: dependsOn"))?;
        // The `endsPattern` of the problem matcher, or of the first of a list that has one; a
        // matcher named by a string, such as `$tsc-watch`, gives none.
        let matchers: Vec<&Value> = match entry.get("problemMatcher") {
            Some(Value::Array(list)) => list.iter().collect(),
            Some(one) => vec![one],
            None => Vec::new(),
        };
        let ends_pattern = matchers
            .iter()
            .filter_map(|m| m.get("background")?.get("endsPattern"))
            .find_map(|p| {
                p.as_str()
                    .or_else(|| p.get("regexp").and_then(Value::as_str))
            })
            .map(String::from);
        tasks.push(Task {
            label,
            kind,
            cwd,
            env: task_env,
            depends_on,
            in_sequence: text(entry, "dependsOrder", &what)?.as_deref() == Some("sequence"),
            background: entry.get("isBackground").and_then(Value::as_bool) == Some(true),
            ends_pattern,
        });
    }
    Ok((tasks, inputs(&object, file)?))
}

/// The task `label` names: one of `tasks`, or the `cargo` or `npm` task that the label's form
/// stands for where none is named so (§2).
pub fn find_task(tasks: &[Task], label: &str) -> Option<Task> {
    if let Some(task) = tasks.iter().find(|t| t.label == label) {
        return Some(task.clone());
    }
    let task = |kind| Task {
        label: label.to_string(),
        kind,
        cwd: None,
        env: Vec::new(),
        depends_on: Vec::new(),
        in_sequence: false,
        background: false,
        ends_pattern: None,
    };
    if let Some(rest) = label.strip_prefix("cargo: ") {
        let mut words = rest.split_whitespace().map(String::from);
        let command = words.next()?;
        return Some(task(TaskKind::Cargo {
            command,
            args: words.collect(),
        }));
    }
    label.strip_prefix("npm: ").map(|script| {
        task(TaskKind::Npm {
            script: script.trim().to_string(),
        })
    })
}

/// Reads `launch.json`, where its text is given.
/// What `launch.json` holds: its configurations, its compounds, and its inputs.
pub type LaunchFile = (Vec<Launch>, Vec<Compound>, Vec<Input>);

pub fn read_launch(content: &str) -> Result<LaunchFile, String> {
    let file = LAUNCH_FILE;
    let object = parse(file, content)?;
    let mut launches = Vec::new();
    for entry in object
        .get("configurations")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let entry = &on_linux(
            entry
                .as_object()
                .ok_or_else(|| format!("{file}: a configuration is no object"))?,
        );
        let name = text(entry, "name", "a configuration")?
            .ok_or_else(|| format!("{file}: a configuration has no name"))?;
        let what = format!("{file}: configuration {name}");
        let kind_name = text(entry, "type", &what)?.unwrap_or_default();
        let request = text(entry, "request", &what)?.unwrap_or_else(|| "launch".into());
        let kind = match kind_name.as_str() {
            "lldb" if request == "launch" => {
                match (entry.get("cargo"), text(entry, "program", &what)?) {
                    (Some(cargo), _) => {
                        let args = strings(cargo.get("args"), &format!("{what}: cargo.args"))?;
                        let filter = cargo.get("filter").and_then(Value::as_object);
                        let field = |key: &str| {
                            filter
                                .and_then(|f| f.get(key))
                                .and_then(Value::as_str)
                                .map(String::from)
                        };
                        LaunchKind::Cargo {
                            args,
                            name: field("name"),
                            kind: field("kind"),
                        }
                    }
                    (None, Some(program)) => LaunchKind::Program(program),
                    (None, None) => return Err(format!("{what} names neither cargo nor program")),
                }
            }
            "node-terminal" => LaunchKind::Command(
                text(entry, "command", &what)?.ok_or_else(|| format!("{what} has no command"))?,
            ),
            "chrome" | "msedge" | "pwa-chrome" | "pwa-msedge" if request == "launch" => {
                LaunchKind::Url(
                    text(entry, "url", &what)?.ok_or_else(|| format!("{what} has no url"))?,
                )
            }
            _ => LaunchKind::NotRun,
        };
        let server_ready = match entry.get("serverReadyAction").and_then(Value::as_object) {
            None => None,
            Some(ready) => {
                let action =
                    text(ready, "action", &what)?.unwrap_or_else(|| "openExternally".into());
                Some(ServerReady {
                    pattern: text(ready, "pattern", &what)?
                        .unwrap_or_else(|| "listening on.* (https?://\\S+|[0-9]+)".into()),
                    uri_format: text(ready, "uriFormat", &what)?,
                    opens: matches!(action.as_str(), "openExternally" | "debugWithChrome"),
                    action,
                })
            }
        };
        launches.push(Launch {
            name,
            kind_name,
            kind,
            args: strings(entry.get("args"), &format!("{what}: args"))?,
            cwd: text(entry, "cwd", &what)?,
            env: env(entry, &what)?,
            pre_launch_task: text(entry, "preLaunchTask", &what)?,
            server_ready,
        });
    }
    let mut compounds = Vec::new();
    for entry in object
        .get("compounds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let entry = entry
            .as_object()
            .ok_or_else(|| format!("{file}: a compound is no object"))?;
        let name = text(entry, "name", "a compound")?
            .ok_or_else(|| format!("{file}: a compound has no name"))?;
        let configurations = strings(
            entry.get("configurations"),
            &format!("{file}: compound {name}"),
        )?;
        compounds.push(Compound {
            name,
            configurations,
        });
    }
    Ok((launches, compounds, inputs(&object, file)?))
}

/// What `${...}` reads: the Workspace's folder, its environment, and the inputs, asked of the
/// user as each is needed (§6).
pub struct Variables<'a> {
    pub folder: &'a str,
    pub env: &'a dyn Fn(&str) -> Option<String>,
    pub input: &'a mut dyn FnMut(&str) -> Result<String, String>,
}

/// A variable Brood substitutes (§6), by what stands between its braces.
#[derive(Clone, Copy)]
enum Known<'a> {
    Folder,
    Basename,
    Separator,
    Env(&'a str),
    Input(&'a str),
}

/// A variable read from what follows its prefix.
type Prefixed = for<'a> fn(&'a str) -> Known<'a>;

/// The one list of the variables Brood substitutes (§6), with the aliases `workspaceRoot` and `/`
/// that VS Code reads too: the names, then the prefixes before a name of its own.
const NAMES: [(&str, Known<'static>); 5] = [
    ("workspaceFolder", Known::Folder),
    ("workspaceRoot", Known::Folder),
    ("workspaceFolderBasename", Known::Basename),
    ("pathSeparator", Known::Separator),
    ("/", Known::Separator),
];
const PREFIXES: [(&str, &str, Prefixed); 2] = [
    ("env:", "name", |n| Known::Env(n)),
    ("input:", "id", |n| Known::Input(n)),
];

/// The variable of `name` from the one list; `None` for any other.
fn known(name: &str) -> Option<Known<'_>> {
    if let Some((_, known)) = NAMES.iter().find(|(n, _)| *n == name) {
        return Some(*known);
    }
    PREFIXES
        .iter()
        .find_map(|(prefix, _, known)| name.strip_prefix(prefix).map(known))
}

/// The refusal of the variable `name`, which Brood does not interpret (§6).
pub fn refusal(name: &str) -> String {
    let read: Vec<String> = NAMES
        .iter()
        .map(|(n, _)| format!("${{{n}}}"))
        .chain(
            PREFIXES
                .iter()
                .map(|(p, what, _)| format!("${{{p}<{what}>}}")),
        )
        .collect();
    let (last, rest) = read.split_last().expect("the list is not empty");
    format!(
        "the variable ${{{name}}} is not interpreted by brood; it reads {}, and {last}",
        rest.join(", ")
    )
}

/// The refusal of an unclosed variable, `written` from its `${` to the end of its text
/// (API-vscode-runs-with-guessed-uri §6).
fn unclosed_refusal(written: &str) -> String {
    format!("the variable {written} is unclosed; brood reads a variable from '${{' to '}}'")
}

/// `text` with each variable substituted; an unknown or unclosed variable is refused by name.
pub fn substitute(text: &str, vars: &mut Variables<'_>) -> Result<String, String> {
    let mut out = String::new();
    for piece in pieces(text) {
        let name = match piece {
            Piece::Text(written) => {
                out.push_str(written);
                continue;
            }
            Piece::Unclosed(written) => return Err(unclosed_refusal(written)),
            Piece::Variable { name, .. } => name,
        };
        let value = match known(name).ok_or_else(|| refusal(name))? {
            Known::Folder => vars.folder.to_string(),
            Known::Basename => vars
                .folder
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string(),
            Known::Separator => "/".to_string(),
            Known::Env(variable) => (vars.env)(variable).unwrap_or_default(),
            Known::Input(id) => (vars.input)(id)?,
        };
        out.push_str(&value);
    }
    Ok(out)
}

/// The names of the variables `texts` hold, in order and once each.
fn names_in<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut names: Vec<&str> = Vec::new();
    for piece in texts.into_iter().flat_map(pieces) {
        if let Piece::Variable { name, .. } = piece
            && !names.contains(&name)
        {
            names.push(name);
        }
    }
    names
}

/// Each `${input:id}` that `texts` hold, in order and once each.
pub fn inputs_in<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    names_in(texts)
        .into_iter()
        .filter_map(|name| match known(name) {
            Some(Known::Input(id)) => Some(id.to_string()),
            _ => None,
        })
        .collect()
}

/// A command line of `command` and `args` as VS Code writes it for bash: an argument with a space
/// that is not quoted already is quoted in single quotes; any other goes as it is, so that the
/// shell expands it (§2, Latitude).
pub fn shell_line(command: &str, args: &[String]) -> String {
    let mut line = command.to_string();
    for arg in args {
        line.push(' ');
        let quoted = arg.len() >= 2
            && ((arg.starts_with('\'') && arg.ends_with('\''))
                || (arg.starts_with('"') && arg.ends_with('"')));
        if arg.is_empty() {
            line.push_str("''");
        } else if arg.chars().any(char::is_whitespace) && !quoted {
            line.push('\'');
            line.push_str(&arg.replace('\'', "'\\''"));
            line.push('\'');
        } else {
            line.push_str(arg);
        }
    }
    line
}

/// The variables of `text` that Brood does not interpret, each by its name (§6).
pub fn unknown_variables(text: &str) -> Vec<String> {
    names_in([text])
        .into_iter()
        .filter(|name| known(name).is_none())
        .map(String::from)
        .collect()
}

/// The refusal of the unclosed variable of `text`, if it holds one, so that a run refuses it before
/// anything runs, as it refuses an unknown one (API-vscode-runs-with-guessed-uri §6).
pub fn unclosed_variable(text: &str) -> Option<String> {
    pieces(text).find_map(|piece| match piece {
        Piece::Unclosed(written) => Some(unclosed_refusal(written)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    //! Verifies: API-vscode-runs-with-guessed-uri G-23
    use super::*;

    const TASKS: &str = r#"{
      // As tauri-container writes it.
      "version": "2.0.0",
      "tasks": [
        { "label": "ui:dev", "type": "shell", "isBackground": true,
          "problemMatcher": { "background": { "beginsPattern": "^x", "endsPattern": "ready in \\d+\\s*ms" } },
          "command": "bun", "args": ["run", "--cwd", "src-web", "dev"] },
        { "label": "web", "type": "shell", "command": "bun run dev",
          "options": { "cwd": "${workspaceFolder}/web", "env": { "A": "1" } } },
        { "label": "all", "dependsOn": ["ui:dev", "web"], "dependsOrder": "sequence", "type": "shell", "command": "true" },
        { "type": "cargo", "command": "build", "args": ["--release"] },
        { "type": "gradle", "label": "other" },
      ],
      "inputs": [
        { "id": "who", "type": "promptString", "description": "Who?", "default": "me" },
        { "id": "mode", "type": "pickString", "options": ["a", { "value": "b", "label": "B" }] }
      ]
    }"#;

    #[test]
    fn tasks_are_read_with_their_dependencies_background_and_inputs() {
        let (tasks, inputs) = read_tasks(TASKS).unwrap();
        let labels: Vec<&str> = tasks.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, ["ui:dev", "web", "all", "cargo: build", "other"]);
        assert!(tasks[0].background);
        assert_eq!(
            tasks[0].ends_pattern.as_deref(),
            Some("ready in \\d+\\s*ms")
        );
        assert_eq!(tasks[1].cwd.as_deref(), Some("${workspaceFolder}/web"));
        assert_eq!(tasks[1].env, [("A".to_string(), "1".to_string())]);
        assert_eq!(tasks[2].depends_on, ["ui:dev", "web"]);
        assert!(tasks[2].in_sequence);
        assert_eq!(inputs[1].options, ["a", "b"]);
        assert_eq!(inputs[0].default.as_deref(), Some("me"));
        // A label of the form `cargo: …` or `npm: …` stands for its task where none is named so.
        assert_eq!(
            find_task(&tasks, "cargo: check").unwrap().kind,
            TaskKind::Cargo {
                command: "check".into(),
                args: Vec::new()
            }
        );
        assert_eq!(
            find_task(&tasks, "npm: dev").unwrap().kind,
            TaskKind::Npm {
                script: "dev".into()
            }
        );
        assert!(find_task(&tasks, "nothing").is_none());
        assert_eq!(
            find_task(&tasks, "other").unwrap().kind,
            TaskKind::Extension("gradle".into())
        );
        let error = read_tasks(r#"{ "tasks": [ { "type": "shell" } ] }"#).unwrap_err();
        assert!(error.contains("has no command"), "{error}");
    }

    #[test]
    fn launch_configurations_are_read_by_their_type_with_server_ready() {
        let (launches, compounds, _) = read_launch(
            r#"{ "configurations": [
              { "name": "Tauri", "type": "lldb", "request": "launch",
                "cargo": { "args": ["build", "--manifest-path=src-tauri/Cargo.toml"], "filter": { "name": "app", "kind": "bin" } },
                "preLaunchTask": "ui:dev", "env": { "RUST_LOG": "debug" } },
              { "name": "CLI", "type": "lldb", "request": "launch", "program": "${workspaceFolder}/target/debug/x", "args": ["-v"] },
              { "name": "Example", "type": "node-terminal", "request": "launch", "command": "bun run example",
                "serverReadyAction": { "pattern": "localhost:([0-9]+)", "uriFormat": "http://localhost:%s", "action": "openExternally" } },
              { "name": "Web", "type": "chrome", "request": "launch", "url": "http://localhost:5173" },
              { "name": "Java", "type": "java", "request": "launch", "mainClass": "X", "preLaunchTask": "build" }
            ], "compounds": [ { "name": "Both", "configurations": ["CLI", "Web"] } ] }"#,
        )
        .unwrap();
        assert_eq!(
            launches[0].kind,
            LaunchKind::Cargo {
                args: vec![
                    "build".into(),
                    "--manifest-path=src-tauri/Cargo.toml".into()
                ],
                name: Some("app".into()),
                kind: Some("bin".into())
            }
        );
        assert_eq!(launches[0].pre_launch_task.as_deref(), Some("ui:dev"));
        assert_eq!(
            launches[1].kind,
            LaunchKind::Program("${workspaceFolder}/target/debug/x".into())
        );
        assert_eq!(
            launches[2].kind,
            LaunchKind::Command("bun run example".into())
        );
        let ready = launches[2].server_ready.clone().unwrap();
        assert!(ready.opens);
        assert_eq!(ready.pattern, "localhost:([0-9]+)");
        assert_eq!(
            launches[3].kind,
            LaunchKind::Url("http://localhost:5173".into())
        );
        assert_eq!(launches[4].kind, LaunchKind::NotRun);
        assert_eq!(compounds[0].configurations, ["CLI", "Web"]);
    }

    #[test]
    fn a_server_ready_action_that_opens_no_browser_has_its_uri_format_unread() {
        // §5, §6: only a URL the host's browser opens is substituted.
        let (launches, _, _) = read_launch(
            r#"{ "configurations": [
              { "name": "Debug", "type": "node-terminal", "request": "launch", "command": "x",
                "serverReadyAction": { "uriFormat": "${input:who} ${file}", "action": "startDebugging" } },
              { "name": "Open", "type": "node-terminal", "request": "launch", "command": "x",
                "serverReadyAction": { "uriFormat": "${input:who} ${file}", "action": "openExternally" } }
            ] }"#,
        )
        .unwrap();
        assert_eq!(launches[0].texts(), ["x"]);
        assert_eq!(launches[1].texts(), ["x", "${input:who} ${file}"]);
    }

    #[test]
    fn variables_are_substituted_and_an_unknown_one_is_refused_by_name() {
        let env = |name: &str| (name == "HOME").then(|| "/home/vscode".to_string());
        let mut asked = Vec::new();
        let mut input = |id: &str| {
            asked.push(id.to_string());
            Ok(format!("<{id}>"))
        };
        let mut vars = Variables {
            folder: "/workspaces/app",
            env: &env,
            input: &mut input,
        };
        assert_eq!(
            substitute(
                "${workspaceFolder}/x ${workspaceFolderBasename} ${env:HOME} ${input:who}${pathSeparator}",
                &mut vars
            )
            .unwrap(),
            "/workspaces/app/x app /home/vscode <who>/"
        );
        let error = substitute("${file}", &mut vars).unwrap_err();
        assert!(error.contains("${file}"), "{error}");
        assert_eq!(asked, ["who"]);
        assert_eq!(
            inputs_in(["a ${input:x} ${input:y}", "${input:x}"]),
            ["x", "y"]
        );
    }

    #[test]
    fn an_unclosed_variable_is_refused_by_name() {
        // Verifies: API-vscode-runs-with-guessed-uri
        let env = |_: &str| None;
        let mut input = |_: &str| Ok(String::new());
        let mut vars = Variables {
            folder: "/workspaces/app",
            env: &env,
            input: &mut input,
        };
        let error = substitute("a ${workspaceFolder} ${b", &mut vars).unwrap_err();
        assert!(error.contains("${b is unclosed"), "{error}");
        assert_eq!(unknown_variables("${file} ${b"), ["file"]);
        let refused = unclosed_variable("${file} ${b").unwrap();
        assert!(refused.contains("${b is unclosed"), "{refused}");
        assert_eq!(unclosed_variable("${file} ${b}"), None);
        assert_eq!(inputs_in(["${input:x} ${input:y"]), ["x"]);
    }

    #[test]
    fn what_substitute_reads_is_what_unknown_variables_lets_pass() {
        // §6: one list of the variables Brood substitutes, the aliases read as before.
        let env = |_: &str| None;
        let mut input = |_: &str| Ok(String::new());
        let mut vars = Variables {
            folder: "/workspaces/app",
            env: &env,
            input: &mut input,
        };
        for name in [
            "workspaceFolder",
            "workspaceRoot",
            "workspaceFolderBasename",
            "pathSeparator",
            "/",
            "env:HOME",
            "input:x",
            "file",
            "command:x",
            "workspaceFolder:app",
        ] {
            let text = format!("${{{name}}}");
            assert_eq!(
                substitute(&text, &mut vars).is_ok(),
                unknown_variables(&text).is_empty(),
                "{text}"
            );
        }
    }

    #[test]
    fn the_refusal_of_a_variable_names_each_one_brood_substitutes() {
        // Verifies: API-vscode-runs-with-guessed-uri
        let refused = refusal("file");
        for name in [
            "workspaceFolder",
            "workspaceRoot",
            "workspaceFolderBasename",
            "pathSeparator",
            "${/}",
            "env:",
            "input:",
        ] {
            assert!(refused.contains(name), "{name}: {refused}");
        }
    }

    #[test]
    fn the_aliases_workspace_root_and_slash_read_as_their_variables() {
        // Verifies: API-vscode-runs-with-guessed-uri
        let env = |_: &str| None;
        let mut input = |_: &str| Ok(String::new());
        let mut vars = Variables {
            folder: "/workspaces/app",
            env: &env,
            input: &mut input,
        };
        assert_eq!(
            substitute("${workspaceRoot}${/}x", &mut vars).unwrap(),
            "/workspaces/app/x"
        );
        assert!(unknown_variables("${workspaceRoot} ${/}").is_empty());
    }

    #[test]
    fn the_aliases_pwa_chrome_and_pwa_msedge_open_their_url() {
        // Verifies: API-vscode-runs-with-guessed-uri
        let (launches, _, _) = read_launch(
            r#"{ "configurations": [
              { "name": "Chrome", "type": "pwa-chrome", "request": "launch", "url": "http://localhost:5173" },
              { "name": "Edge", "type": "pwa-msedge", "request": "launch", "url": "http://localhost:4173" }
            ] }"#,
        )
        .unwrap();
        assert_eq!(
            launches[0].kind,
            LaunchKind::Url("http://localhost:5173".into())
        );
        assert_eq!(
            launches[1].kind,
            LaunchKind::Url("http://localhost:4173".into())
        );
    }

    #[test]
    fn a_shell_line_quotes_what_bash_would_read() {
        let args = |list: &[&str]| list.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        assert_eq!(
            shell_line("bun", &args(&["run", "--cwd", "src web", "it's x"])),
            "bun run --cwd 'src web' 'it'\\''s x'"
        );
        // As VS Code: what the shell expands stays bare, and a quoted argument stays as it is.
        assert_eq!(
            shell_line("ls", &args(&["$HOME/x", "*.ts", "'a b'"])),
            "ls $HOME/x *.ts 'a b'"
        );
        assert_eq!(
            unknown_variables("${env:A} ${file} ${workspaceFolder} ${command:x}"),
            ["file", "command:x"]
        );
    }
}
