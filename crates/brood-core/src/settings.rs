//! The user's settings: one JSON file on the host, which gives options their defaults
//! (API-settings-hold-without-restart). The file is an object of keys such as `start.claude`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::profiles::Logins;
use crate::trust::{self, Trusted};
use crate::workspace::Request;

pub const LOGINS_DEFAULT: &str = "logins.default";
pub const LOGINS_TRUSTED: &str = "logins.trusted";
pub const START_CLAUDE: &str = "start.claude";
pub const START_GH: &str = "start.gh";
pub const START_CLONE_INTO: &str = "start.cloneInto";
pub const TELEMETRY_OTLP: &str = "telemetry.otlp";
pub const WORKSPACES_ENDPOINT: &str = "telemetry.workspaces.endpoint";
pub const WORKSPACES_PROTOCOL: &str = "telemetry.workspaces.protocol";
pub const WORKSPACES_METRICS: &str = "telemetry.workspaces.metrics";
pub const WORKSPACES_LOGS: &str = "telemetry.workspaces.logs";
pub const WORKSPACES_TRACES: &str = "telemetry.workspaces.traces";
pub const WORKSPACES_METRIC_INTERVAL: &str = "telemetry.workspaces.metricInterval";
pub const CLAUDE_TELEMETRY: &str = "claude.telemetry";
pub const CLAUDE_TRACES: &str = "claude.telemetryTraces";
pub const CLAUDE_LOG_INTERVAL: &str = "claude.telemetryLogInterval";
pub const CLAUDE_REPOSITORY: &str = "claude.telemetryRepository";

/// The protocols of OTLP, the built-in one first.
const PROTOCOLS: [&str; 3] = ["http/protobuf", "http/json", "grpc"];

/// What a setting takes, with its built-in value.
#[derive(Clone, Copy)]
enum Kind {
    /// The choice of logins for a local folder: `host`, `none`, or a profile's name.
    Logins,
    /// The trusted sources, each with the logins it gives a Git URL's Workspace.
    Trusted,
    Flag(bool),
    /// An absolute folder of the host, or `null`.
    Folder,
    /// The base URL of an OTLP/HTTP collector, or `null`.
    Collector,
    /// The base URL of a collector as a container reaches it, or `null`.
    Address,
    Protocol,
    /// Milliseconds, at least 1000.
    Interval(u64),
}

/// Every setting (§2, and OPS-telemetry-of-serve-and-workspaces §8).
const SETTINGS: &[(&str, Kind)] = &[
    (LOGINS_DEFAULT, Kind::Logins),
    (LOGINS_TRUSTED, Kind::Trusted),
    (START_CLAUDE, Kind::Flag(true)),
    (START_GH, Kind::Flag(true)),
    (START_CLONE_INTO, Kind::Folder),
    (TELEMETRY_OTLP, Kind::Collector),
    (WORKSPACES_ENDPOINT, Kind::Address),
    (WORKSPACES_PROTOCOL, Kind::Protocol),
    (WORKSPACES_METRICS, Kind::Flag(true)),
    (WORKSPACES_LOGS, Kind::Flag(true)),
    (WORKSPACES_TRACES, Kind::Flag(true)),
    (WORKSPACES_METRIC_INTERVAL, Kind::Interval(10000)),
    (CLAUDE_TELEMETRY, Kind::Flag(true)),
    (CLAUDE_TRACES, Kind::Flag(true)),
    (CLAUDE_LOG_INTERVAL, Kind::Interval(5000)),
    (CLAUDE_REPOSITORY, Kind::Flag(true)),
];

impl Kind {
    fn built_in(self) -> Value {
        match self {
            Kind::Logins => Logins::default().to_string().into(),
            Kind::Trusted => Map::new().into(),
            Kind::Flag(value) => value.into(),
            Kind::Folder | Kind::Collector | Kind::Address => Value::Null,
            Kind::Protocol => PROTOCOLS[0].into(),
            Kind::Interval(value) => value.into(),
        }
    }

    /// What is wrong with `value`, where it is not allowed.
    fn check(self, value: &Value) -> Result<(), String> {
        let allowed = match (self, value) {
            (Kind::Logins, value) => value.as_str().is_some_and(|t| Logins::parse(t).is_ok()),
            (Kind::Flag(_), value) => value.is_boolean(),
            (Kind::Protocol, value) => value.as_str().is_some_and(|t| PROTOCOLS.contains(&t)),
            (Kind::Interval(_), value) => value.as_u64().is_some_and(|ms| ms >= 1000),
            (_, Value::Null) => true,
            (Kind::Folder, Value::String(path)) => path.starts_with('/'),
            (Kind::Collector, Value::String(url)) => is_base_url(url, &["http://"]),
            (Kind::Address, Value::String(url)) => is_base_url(url, &["http://", "https://"]),
            _ => false,
        };
        let takes = match self {
            Kind::Trusted => return trusted(value).map(|_| ()),
            Kind::Logins => {
                "it takes host, none, or the name of a login profile, with :claude or :gh after it \
                 for that login alone, or one of each as in host:claude,work:gh"
            }
            Kind::Flag(_) => "it takes true or false",
            Kind::Folder => "it takes an absolute folder of the host",
            Kind::Collector => {
                "it takes a base URL such as http://localhost:4318, without a user or a query"
            }
            Kind::Address => {
                "it takes a base URL as a container reaches it, such as http://172.17.0.1:4318, \
                 without a user or a query"
            }
            Kind::Protocol => "it takes http/protobuf, http/json, or grpc",
            Kind::Interval(_) => "it takes milliseconds, at least 1000",
        };
        allowed.then_some(()).ok_or(takes.into())
    }
}

/// A URL of one of `schemes`, with nothing that can hold a secret (§5).
fn is_base_url(url: &str, schemes: &[&str]) -> bool {
    let rest = schemes.iter().find_map(|scheme| {
        let (start, rest) = url.split_at_checked(scheme.len())?;
        start.eq_ignore_ascii_case(scheme).then_some(rest)
    });
    rest.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
        && !url.contains(|c: char| c.is_whitespace() || c.is_control() || "@?#".contains(c))
}

/// The trusted sources `value` holds, or what is wrong with it.
fn trusted(value: &Value) -> Result<Vec<Trusted>, String> {
    let entries = value.as_object().ok_or(
        "it takes an object that gives each source, such as github.com/hivevm/brood or \
         github.com/hivevm/*, host, none, or the name of a login profile",
    )?;
    let mut list: Vec<Trusted> = Vec::new();
    for (source, logins) in entries {
        trust::check(source).map_err(|e| e.to_string())?;
        if let Some(twice) = list.iter().find(|t| trust::same(&t.source, source)) {
            return Err(format!(
                "'{}' and '{source}' name the same source",
                twice.source
            ));
        }
        let logins = logins.as_str().ok_or_else(|| {
            format!("'{source}' takes host, none, or the name of a login profile")
        })?;
        list.push(Trusted {
            source: source.clone(),
            logins: Logins::parse(logins).map_err(|e| format!("'{source}': {e}"))?,
        });
    }
    Ok(list)
}

fn kind(key: &str) -> Option<Kind> {
    SETTINGS.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// Why the settings were not read or not changed.
#[derive(Debug, PartialEq, Eq)]
pub enum SettingsError {
    /// The change names an unknown key or a value not allowed; the file is as it was.
    Refused(String),
    /// The file cannot be read or written, or holds what is not allowed.
    File(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(why) | Self::File(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for SettingsError {}

/// A setting as `brood settings` and the API list it (§7, §8).
#[derive(Debug, PartialEq, Eq)]
pub struct Listed {
    pub key: &'static str,
    pub value: Value,
    /// `built-in`, `file`, or the name of the variable that wins over both.
    pub from: String,
}

/// What a call asks of a start, where it names it.
#[derive(Debug, Default)]
pub struct Asked {
    /// The folder to clone into; an empty one means the volume.
    pub into: Option<OsString>,
    pub claude: Option<bool>,
    pub gh: Option<bool>,
    /// Telemetry is on whatever the settings say, as for `brood serve --otlp`.
    pub exports: bool,
    pub request: Request,
}

/// What a start does, with the settings in place of what the call does not name.
#[derive(Debug)]
pub struct Start {
    pub into: Option<PathBuf>,
    pub request: Request,
}

/// The settings the file holds.
#[derive(Debug, Default)]
pub struct Kept {
    values: Map<String, Value>,
    /// The keys Brood does not know, which it keeps and names (§6).
    pub unknown: Vec<String>,
}

/// `brood/settings.json` under `$XDG_CONFIG_HOME`, else under `~/.config` (§1); `None` where the
/// host names neither folder.
pub fn file(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    folder(env).map(|brood| brood.join("settings.json"))
}

/// The folder of Brood in the user's configuration.
pub(crate) fn folder(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let absolute = |name: &str| env(name).filter(|v| v.starts_with('/')).map(PathBuf::from);
    let config = absolute("XDG_CONFIG_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".config")))?;
    Some(config.join("brood"))
}

impl Kept {
    /// Reads the file of the host's user, and refuses one that is no valid JSON or holds a value
    /// not allowed, by its name and the key (§6).
    pub fn read(env: &dyn Fn(&str) -> Option<String>) -> Result<Self, SettingsError> {
        match file(env) {
            Some(file) => Self::from(&file, read_object(&file)?),
            None => Ok(Self::default()),
        }
    }

    fn from(file: &Path, values: Map<String, Value>) -> Result<Self, SettingsError> {
        let mut unknown = Vec::new();
        for (key, value) in &values {
            match kind(key) {
                None => unknown.push(key.clone()),
                Some(kind) => kind.check(value).map_err(|why| {
                    SettingsError::File(format!(
                        "{}: {key} is {value}; {why}. `brood settings --unset {key}` takes it back",
                        file.display()
                    ))
                })?,
            }
        }
        Ok(Self { values, unknown })
    }

    fn value(&self, key: &str) -> Value {
        self.values.get(key).cloned().unwrap_or_else(|| {
            kind(key)
                .expect("a key of the settings is asked for")
                .built_in()
        })
    }

    fn text(&self, key: &str) -> Option<String> {
        self.value(key).as_str().map(String::from)
    }

    /// Every setting with its value and where that comes from (§7).
    pub fn list(&self, env: &dyn Fn(&str) -> Option<String>) -> Vec<Listed> {
        SETTINGS
            .iter()
            .map(|(key, _)| {
                let (value, from) = match otlp_variable(env).filter(|_| *key == TELEMETRY_OTLP) {
                    Some((name, value)) => (value, name.to_string()),
                    None if self.values.contains_key(*key) => (self.value(key), "file".into()),
                    None => (self.value(key), "built-in".into()),
                };
                Listed { key, value, from }
            })
            .collect()
    }

    /// The choice of logins for a local folder that names none
    /// (SEC-logins-sourced-per-program §7).
    pub fn logins(&self) -> Logins {
        let text = self.text(LOGINS_DEFAULT).unwrap_or_default();
        Logins::parse(&text).unwrap_or_default()
    }

    /// The trusted sources, which give a Git URL's Workspace its logins
    /// (SEC-logins-given-by-trusted-sources §2).
    pub fn trusted(&self) -> Vec<Trusted> {
        trusted(&self.value(LOGINS_TRUSTED)).unwrap_or_default()
    }

    /// The logins a new Workspace gets where its start names none, and the trusted source that gives
    /// them: those of the Git URL `url`, or of a local folder without one
    /// (SEC-logins-sourced-per-program §2). A clone that Brood does not know gets none all the same.
    pub fn usual_logins(&self, url: Option<&str>) -> (Logins, Option<String>) {
        let Some(url) = url else {
            return (self.logins(), None);
        };
        match trust::matching(&self.trusted(), url) {
            Some(entry) => (entry.logins.clone(), Some(entry.source.clone())),
            None => (Logins::NONE, None),
        }
    }

    /// The collector `brood serve` sends to where neither its option nor a variable says (§3).
    pub fn otlp(&self, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
        match otlp_variable(env) {
            Some(_) => None,
            None => self.text(TELEMETRY_OTLP),
        }
    }

    /// Whether a setting or a variable names a collector (OPS-telemetry-of-serve-and-workspaces §7).
    pub fn telemetry_is_on(&self, env: &dyn Fn(&str) -> Option<String>) -> bool {
        match otlp_variable(env) {
            Some((_, value)) => !value.is_null(),
            None => self.text(TELEMETRY_OTLP).is_some(),
        }
    }

    /// The variables by which the software of a Workspace sends telemetry of its own, none without
    /// the collector's address (OPS-telemetry-of-serve-and-workspaces §7, §8).
    fn telemetry_of_workspaces(&self) -> BTreeMap<String, String> {
        let Some(endpoint) = self.text(WORKSPACES_ENDPOINT) else {
            return BTreeMap::new();
        };
        let on = |key| self.value(key) == Value::Bool(true);
        let exporter = |key| if on(key) { "otlp" } else { "none" }.to_string();
        let mut variables = BTreeMap::from([
            ("OTEL_EXPORTER_OTLP_ENDPOINT", endpoint),
            (
                "OTEL_EXPORTER_OTLP_PROTOCOL",
                self.text(WORKSPACES_PROTOCOL).unwrap_or_default(),
            ),
            ("OTEL_METRICS_EXPORTER", exporter(WORKSPACES_METRICS)),
            ("OTEL_LOGS_EXPORTER", exporter(WORKSPACES_LOGS)),
            ("OTEL_TRACES_EXPORTER", exporter(WORKSPACES_TRACES)),
            (
                "OTEL_METRIC_EXPORT_INTERVAL",
                self.value(WORKSPACES_METRIC_INTERVAL).to_string(),
            ),
        ]);
        if on(CLAUDE_TELEMETRY) {
            variables.insert("CLAUDE_CODE_ENABLE_TELEMETRY", "1".into());
            variables.insert(
                "OTEL_LOGS_EXPORT_INTERVAL",
                self.value(CLAUDE_LOG_INTERVAL).to_string(),
            );
            if on(CLAUDE_TRACES) {
                variables.insert("CLAUDE_CODE_ENHANCED_TELEMETRY_BETA", "1".into());
            }
            if on(CLAUDE_REPOSITORY) {
                variables.insert("OTEL_METRICS_INCLUDE_REPOSITORY", "true".into());
            }
        }
        variables
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect()
    }

    /// The start of `source`: what the call names, and the settings for the rest (§3). They never
    /// give what protects the host, which `asked.request` alone holds (§4); the trusted sources are
    /// matched once the clone is known.
    pub fn start(&self, source: &str, asked: Asked, env: &dyn Fn(&str) -> Option<String>) -> Start {
        let Asked {
            into,
            claude,
            gh,
            exports,
            mut request,
        } = asked;
        if exports || self.telemetry_is_on(env) {
            request.telemetry = self.telemetry_of_workspaces();
        }
        request.default_logins = self.logins();
        request.trusted = self.trusted();
        request.clones_in = self.text(START_CLONE_INTO).map(PathBuf::from);
        let into = match into {
            Some(into) => Some(into).filter(|i| !i.is_empty()).map(PathBuf::from),
            None => {
                let kept = self
                    .text(START_CLONE_INTO)
                    .filter(|_| crate::git::is_url(source));
                request.into_is_default = kept.is_some();
                kept.map(PathBuf::from)
            }
        };
        request.with_claude =
            claude.unwrap_or_else(|| self.value(START_CLAUDE) == Value::Bool(true));
        request.with_gh = gh.unwrap_or_else(|| self.value(START_GH) == Value::Bool(true));
        Start { into, request }
    }
}

/// The variable that names the collector, or turns the export off, and the value it gives. A
/// user or a query in its URL is left out, since either can hold a secret.
fn otlp_variable(env: &dyn Fn(&str) -> Option<String>) -> Option<(&'static str, Value)> {
    let set = |name: &str| env(name).filter(|v| !v.trim().is_empty());
    let off = "OTEL_SDK_DISABLED";
    if set(off).is_some_and(|v| v.trim().eq_ignore_ascii_case("true")) {
        return Some((off, Value::Null));
    }
    [
        "OTEL_EXPORTER_OTLP_ENDPOINT",
        "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
        "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT",
        "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT",
    ]
    .into_iter()
    .find_map(|name| {
        let url = set(name)?;
        let url = url.trim().split(['?', '#']).next().unwrap_or_default();
        let shown = match url.split_once("://") {
            Some((scheme, rest)) => {
                let end = rest.find('/').unwrap_or(rest.len());
                let host = rest[..end].rfind('@').map_or(0, |at| at + 1);
                format!("{scheme}://{}", &rest[host..])
            }
            None => url.to_string(),
        };
        Some((name, shown.into()))
    })
}

/// The value `text` gives the setting `key`, as `brood settings <key> <value>` takes it.
pub fn parse(key: &str, text: &str) -> Value {
    match (kind(key), text) {
        (Some(Kind::Flag(_)), "true") => true.into(),
        (Some(Kind::Flag(_)), "false") => false.into(),
        (Some(Kind::Interval(_)), text) => text.parse::<u64>().map_or(text.into(), Value::from),
        (Some(Kind::Trusted), text) => serde_json::from_str(text).unwrap_or_else(|_| text.into()),
        _ => text.into(),
    }
}

/// Changes the settings `changes` names, all or none; `None` takes one back to its built-in value.
/// The file is replaced whole, under a lock (§1).
pub fn change(
    env: &dyn Fn(&str) -> Option<String>,
    changes: &[(String, Option<Value>)],
) -> Result<Kept, SettingsError> {
    for (key, value) in changes {
        let kind = kind(key).ok_or_else(|| {
            let keys: Vec<&str> = SETTINGS.iter().map(|(k, _)| *k).collect();
            SettingsError::Refused(format!(
                "no setting is named '{key}'; there are {}",
                keys.join(", ")
            ))
        })?;
        if let Some(value) = value {
            kind.check(value)
                .map_err(|why| SettingsError::Refused(format!("{key} cannot be {value}: {why}")))?;
            // A profile that does not exist would make each start that gets it refuse.
            let named = match kind {
                Kind::Logins => Logins::parse(value.as_str().unwrap_or_default())
                    .into_iter()
                    .collect(),
                Kind::Trusted => trusted(value)
                    .into_iter()
                    .flatten()
                    .map(|t| t.logins)
                    .collect(),
                _ => Vec::new(),
            };
            for logins in &named {
                profile_exists(env, key, logins)?;
            }
        }
    }
    update(env, |values| {
        for (key, value) in changes {
            match value {
                Some(value) => values.insert(key.clone(), value.clone()),
                None => values.remove(key),
            };
        }
        Ok(())
    })
}

fn profile_exists(
    env: &dyn Fn(&str) -> Option<String>,
    key: &str,
    logins: &Logins,
) -> Result<(), SettingsError> {
    for name in logins.profiles() {
        crate::profiles::folder(env, name)
            .map_err(|e| SettingsError::Refused(format!("{key}: {e}")))?;
    }
    Ok(())
}

/// Gives the trusted source `source` the choice `logins`, or takes it off the list with `None`,
/// and leaves every other one as it is (§7).
pub fn trust(
    env: &dyn Fn(&str) -> Option<String>,
    source: &str,
    logins: Option<&Logins>,
) -> Result<Kept, SettingsError> {
    let refused = |e: crate::CoreError| SettingsError::Refused(e.to_string());
    trust::check(source).map_err(refused)?;
    if let Some(logins) = logins {
        profile_exists(env, LOGINS_TRUSTED, logins)?;
    }
    update(env, |values| {
        let list = values
            .entry(LOGINS_TRUSTED)
            .or_insert_with(|| Kind::Trusted.built_in());
        let Some(list) = list.as_object_mut() else {
            return Err(SettingsError::File(format!(
                "{LOGINS_TRUSTED} is no object; `brood settings --unset {LOGINS_TRUSTED}` takes it \
                 back"
            )));
        };
        let before = list.len();
        list.retain(|entry, _| !trust::same(entry, source));
        match logins {
            Some(logins) => {
                list.insert(source.into(), logins.to_string().into());
            }
            None if list.len() == before => {
                return Err(SettingsError::Refused(format!(
                    "'{source}' is not on the list of trusted sources"
                )));
            }
            None => {}
        }
        if list.is_empty() {
            values.remove(LOGINS_TRUSTED);
        }
        Ok(())
    })
}

/// Changes the values of the file by `change`, under the lock (§1). Nothing is written where it
/// refuses.
fn update(
    env: &dyn Fn(&str) -> Option<String>,
    change: impl FnOnce(&mut Map<String, Value>) -> Result<(), SettingsError>,
) -> Result<Kept, SettingsError> {
    let named = file(env).ok_or_else(|| {
        SettingsError::File(
            "the host names no folder for settings: neither XDG_CONFIG_HOME nor HOME is set".into(),
        )
    })?;
    let failed =
        |e: std::io::Error| SettingsError::File(format!("cannot change {}: {e}", named.display()));
    let folder = named.parent().expect("the file is in the folder brood");
    let _lock = lock(folder, "settings.lock").map_err(failed)?;
    let before = read_object(&named)?;
    let mut values = before.clone();
    change(&mut values)?;
    if values != before {
        // A link to a file elsewhere, such as one of a folder of dotfiles, stays a link.
        let target = std::fs::canonicalize(&named).unwrap_or_else(|_| named.clone());
        write_whole(&target, &values).map_err(failed)?;
    }
    // Checked only now: a file with two wrong values is mended one after the other, and the one
    // that is left is named.
    let changed = values != before;
    Kept::from(&named, values).map_err(|e| match e {
        SettingsError::File(why) if changed => {
            SettingsError::File(format!("the change is made, and one fault is left: {why}"))
        }
        e => e,
    })
}

/// Holds the lock `name` in Brood's `folder`, which it makes where it is missing, until the file is
/// dropped.
pub(crate) fn lock(folder: &Path, name: &str) -> std::io::Result<File> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(folder.join(name))?;
    lock.lock()?;
    Ok(lock)
}

pub(crate) fn read_object(file: &Path) -> Result<Map<String, Value>, SettingsError> {
    let fault = |why: String| SettingsError::File(format!("{}: {why}", file.display()));
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(fault(format!("the file cannot be read: {e}"))),
    };
    match serde_json::from_str(&text) {
        Ok(Value::Object(values)) => Ok(values),
        Ok(_) => Err(fault("the file holds no JSON object".into())),
        Err(e) => Err(fault(format!("the file holds no valid JSON: {e}"))),
    }
}

/// Writes `values` beside `file`, readable by its user alone, and renames it over `file`.
pub(crate) fn write_whole(file: &Path, values: &Map<String, Value>) -> std::io::Result<()> {
    let part = file.with_extension("json.new");
    match std::fs::remove_file(&part) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut written = File::options()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&part)?;
    let text = serde_json::to_string_pretty(values)? + "\n";
    written.write_all(text.as_bytes())?;
    written.sync_all()?;
    std::fs::rename(&part, file)
}

#[cfg(test)]
mod tests {
    //! Verifies: API-settings-hold-without-restart
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    /// A home of the test's own.
    struct Home(PathBuf);

    impl Home {
        fn new(case: &str) -> Self {
            let home =
                std::env::temp_dir().join(format!("brood-settings-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            std::fs::create_dir_all(&home).unwrap();
            Self(home)
        }

        fn env(&self) -> impl Fn(&str) -> Option<String> + use<> {
            let home = self.0.display().to_string();
            move |name| (name == "HOME").then(|| home.clone())
        }

        fn file(&self) -> PathBuf {
            self.0.join(".config/brood/settings.json")
        }

        fn write(&self, text: &str) {
            std::fs::create_dir_all(self.file().parent().unwrap()).unwrap();
            std::fs::write(self.file(), text).unwrap();
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn set(key: &str, value: Value) -> Vec<(String, Option<Value>)> {
        vec![(key.into(), Some(value))]
    }

    fn with(values: Value) -> Kept {
        let Value::Object(values) = values else {
            panic!("an object");
        };
        Kept::from(Path::new("/settings.json"), values).unwrap()
    }

    #[test]
    fn the_file_is_in_the_users_configuration() {
        let env = |pairs: &'static [(&str, &str)]| {
            move |name: &str| {
                let found = pairs.iter().find(|(k, _)| *k == name);
                found.map(|(_, v)| v.to_string())
            }
        };
        let at = |pairs| file(&env(pairs)).map(|f| f.display().to_string());
        assert_eq!(
            at(&[("XDG_CONFIG_HOME", "/cfg"), ("HOME", "/home/me")]).as_deref(),
            Some("/cfg/brood/settings.json")
        );
        for pairs in [
            &[("HOME", "/home/me")] as &'static [(&str, &str)],
            &[("XDG_CONFIG_HOME", ""), ("HOME", "/home/me")],
            &[("XDG_CONFIG_HOME", "relative"), ("HOME", "/home/me")],
        ] {
            assert_eq!(
                at(pairs).as_deref(),
                Some("/home/me/.config/brood/settings.json")
            );
        }
        // Without a home, the built-in values hold, and a change is refused.
        assert!(
            Kept::read(&env(&[]))
                .unwrap()
                .start("/src", Asked::default(), &|_| None)
                .request
                .with_claude
        );
        let error = change(&env(&[]), &set(START_CLAUDE, json!(false))).unwrap_err();
        assert!(error.to_string().contains("HOME"), "{error}");
    }

    #[test]
    fn a_change_makes_the_file_for_its_user_alone_and_nothing_before_does() {
        let home = Home::new("file");
        let env = home.env();
        assert!(Kept::read(&env).unwrap().list(&env).len() >= 3);
        change(&env, &[(START_CLAUDE.into(), None)]).unwrap();
        assert!(!home.file().exists(), "taking back nothing makes no file");
        change(&env, &set(START_CLAUDE, json!(false))).unwrap();
        let mode = std::fs::metadata(home.file()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        std::fs::set_permissions(home.file(), std::fs::Permissions::from_mode(0o644)).unwrap();
        change(&env, &set(START_CLONE_INTO, json!("/src"))).unwrap();
        let mode = std::fs::metadata(home.file()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let text = std::fs::read_to_string(home.file()).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap(),
            json!({ "start.claude": false, "start.cloneInto": "/src" })
        );
        change(&env, &[(START_CLAUDE.into(), None)]).unwrap();
        assert!(
            Kept::read(&env)
                .unwrap()
                .start("/src", Asked::default(), &|_| None)
                .request
                .with_claude
        );
    }

    #[test]
    fn a_link_to_the_file_stays_one() {
        let home = Home::new("link");
        let elsewhere = home.0.join("dotfiles.json");
        std::fs::write(&elsewhere, "{}").unwrap();
        std::fs::create_dir_all(home.file().parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&elsewhere, home.file()).unwrap();
        change(&home.env(), &set(START_CLAUDE, json!(false))).unwrap();
        assert!(home.file().is_symlink());
        let text = std::fs::read_to_string(elsewhere).unwrap();
        assert!(text.contains("start.claude"), "{text}");
    }

    // Verifies: G-4 G-37
    #[test]
    fn the_call_wins_over_the_file_and_the_file_over_the_built_in_value() {
        let url = "https://example.com/a.git";
        let none = with(json!({}));
        let all = with(json!({ "start.claude": false, "start.cloneInto": "/src" }));
        let built_in = none.start(url, Asked::default(), &|_| None);
        assert!(built_in.request.with_claude && built_in.into.is_none());
        let kept = all.start(url, Asked::default(), &|_| None);
        assert!(!kept.request.with_claude && kept.request.into_is_default);
        assert_eq!(kept.into.as_deref(), Some(Path::new("/src")));
        // Verifies: OPS-gh-installed-without-login
        let gh = |kept: &Kept, gh| {
            let asked = Asked {
                gh,
                ..Asked::default()
            };
            kept.start(url, asked, &|_| None).request.with_gh
        };
        let off = with(json!({ "start.gh": false }));
        assert!(gh(&none, None) && !gh(&none, Some(false)));
        assert!(!gh(&off, None) && gh(&off, Some(true)));
        let asked = |into: &str| Asked {
            into: Some(into.into()),
            claude: Some(true),
            ..Asked::default()
        };
        let named = all.start(url, asked("/other"), &|_| None);
        assert!(named.request.with_claude && !named.request.into_is_default);
        assert_eq!(named.into.as_deref(), Some(Path::new("/other")));
        assert_eq!(
            all.start(url, asked(""), &|_| None).into,
            None,
            "the volume"
        );
        // A local folder is cloned nowhere.
        let folder = all.start("/src/a", Asked::default(), &|_| None);
        assert_eq!(folder.into, None);
        assert!(!folder.request.into_is_default);
    }

    #[test]
    fn a_variable_wins_over_the_file_and_is_named_without_its_secrets() {
        let kept = with(json!({ "telemetry.otlp": "http://kept:4318" }));
        let listed = |env: &dyn Fn(&str) -> Option<String>| {
            let all = kept.list(env);
            let one = all.into_iter().find(|l| l.key == TELEMETRY_OTLP).unwrap();
            (one.value, one.from)
        };
        let none = |_: &str| None;
        assert_eq!(listed(&none), (json!("http://kept:4318"), "file".into()));
        assert_eq!(kept.otlp(&none).as_deref(), Some("http://kept:4318"));
        for (name, value, shown) in [
            ("OTEL_SDK_DISABLED", "true", Value::Null),
            (
                "OTEL_EXPORTER_OTLP_ENDPOINT",
                "http://me:secret@host:1/x?key=secret",
                json!("http://host:1/x"),
            ),
            (
                "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT",
                "http://host:2",
                json!("http://host:2"),
            ),
        ] {
            let env = move |asked: &str| (asked == name).then(|| value.to_string());
            assert_eq!(listed(&env), (shown, name.to_string()));
            assert_eq!(kept.otlp(&env), None, "{name}");
        }
        let built_in = with(json!({})).list(&none);
        assert!(
            built_in.iter().all(|l| l.from == "built-in"),
            "{built_in:?}"
        );
    }

    // Verifies: API-settings-hold-without-restart
    #[test]
    fn a_git_url_gets_nothing_that_protects_the_host_from_the_settings() {
        // Every setting there is, set.
        let values: Map<String, Value> = SETTINGS
            .iter()
            .map(|(key, kind)| {
                let value = match kind {
                    Kind::Logins => json!("work"),
                    Kind::Trusted => json!({ "example.com/team/*": "host" }),
                    Kind::Flag(built_in) => json!(!built_in),
                    Kind::Folder => json!("/src"),
                    Kind::Collector | Kind::Address => json!("http://localhost:4318"),
                    Kind::Protocol => json!("grpc"),
                    Kind::Interval(_) => json!(60000),
                };
                (key.to_string(), value)
            })
            .collect();
        let kept = with(Value::Object(values));
        let request = kept
            .start("https://example.com/a.git", Asked::default(), &|_| None)
            .request;
        assert_eq!(request.logins_of(true), Logins::NONE);
        assert_eq!(
            request,
            Request {
                into_is_default: true,
                default_logins: Logins::parse("work").unwrap(),
                trusted: kept.trusted(),
                clones_in: Some("/src".into()),
                telemetry: kept.telemetry_of_workspaces(),
                ..Request::default()
            }
        );
    }

    #[test]
    fn a_fault_of_the_file_is_refused_by_its_name_and_the_key() {
        let home = Home::new("fault");
        let env = home.env();
        for (text, says) in [
            ("{", "no valid JSON"),
            ("[]", "no JSON object"),
            (r#"{ "start.claude": "yes" }"#, "start.claude is \"yes\""),
            (r#"{ "start.claude": null }"#, "start.claude is null"),
            (
                r#"{ "start.cloneInto": "src" }"#,
                "start.cloneInto is \"src\"",
            ),
            (r#"{ "telemetry.otlp": "https://x" }"#, "telemetry.otlp"),
        ] {
            home.write(text);
            let error = Kept::read(&env).unwrap_err();
            assert!(matches!(error, SettingsError::File(_)), "{error:?}");
            let error = error.to_string();
            let file = home.file().display().to_string();
            assert!(error.contains(&file) && error.contains(says), "{error}");
        }
        // Setting the key that is wrong mends the file; a file that is no JSON stays as it is.
        home.write(r#"{ "start.claude": "yes" }"#);
        change(&env, &set(START_CLAUDE, json!(true))).unwrap();
        // Two wrong ones are mended one by one, and the one left is named.
        home.write(r#"{ "start.claude": "yes", "start.cloneInto": 7 }"#);
        let error = change(&env, &[(START_CLAUDE.into(), None)]).unwrap_err();
        let error = error.to_string();
        assert!(
            error.contains("the change is made") && error.contains("start.cloneInto"),
            "{error}"
        );
        change(&env, &[(START_CLONE_INTO.into(), None)]).unwrap();
        home.write("{");
        change(&env, &set(START_CLAUDE, json!(true))).unwrap_err();
        assert_eq!(std::fs::read_to_string(home.file()).unwrap(), "{");
    }

    #[test]
    fn a_change_not_allowed_changes_nothing() {
        let home = Home::new("refused");
        let env = home.env();
        for (key, value) in [
            ("start.unknown", json!(true)),
            (LOGINS_DEFAULT, json!("No Name")),
            (LOGINS_DEFAULT, json!("no-such-profile")),
            (LOGINS_DEFAULT, json!("host:claude,no-such-profile:gh")),
            (LOGINS_DEFAULT, json!("host:gh,host:gh")),
            (LOGINS_TRUSTED, json!(["github.com/a/b"])),
            (LOGINS_TRUSTED, json!({ "github.com/*": "host" })),
            (LOGINS_TRUSTED, json!({ "github.com/a/b": true })),
            (LOGINS_TRUSTED, json!({ "github.com/a/b": "No Name" })),
            (
                LOGINS_TRUSTED,
                json!({ "github.com/a/b": "no-such-profile" }),
            ),
            (
                LOGINS_TRUSTED,
                json!({ "github.com/a/b": "host", "GitHub.com/a/b.git": "none" }),
            ),
            (START_CLAUDE, json!("false")),
            (START_CLONE_INTO, json!("src")),
            (START_CLONE_INTO, json!(7)),
            (TELEMETRY_OTLP, json!("https://host:4318")),
            (TELEMETRY_OTLP, json!("http://")),
            (TELEMETRY_OTLP, json!("http:///v1")),
            (TELEMETRY_OTLP, json!("http://me:secret@host:4318")),
            (TELEMETRY_OTLP, json!("http://host:4318?key=secret")),
        ] {
            let mut changes = set(START_CLONE_INTO, json!("/src"));
            changes.extend(set(key, value));
            let error = change(&env, &changes).unwrap_err();
            assert!(
                matches!(&error, SettingsError::Refused(why) if why.contains(key)),
                "{error}"
            );
            assert!(!home.file().exists(), "{key}");
        }
    }

    // Verifies: API-settings-hold-without-restart
    #[test]
    fn one_trusted_source_is_set_and_taken_off_beside_the_others() {
        let home = Home::new("trust");
        let env = home.env();
        let listed = || {
            let kept = Kept::read(&env).unwrap().trusted();
            let entry = |t: Trusted| format!("{}={}", t.source, t.logins);
            kept.into_iter().map(entry).collect::<Vec<_>>()
        };
        trust(&env, "github.com/hivevm/*", Some(&Logins::HOST)).unwrap();
        trust(&env, "github.com/hivevm/x", Some(&Logins::NONE)).unwrap();
        // Another spelling of an entry takes its place.
        trust(&env, "GitHub.com/hivevm/x.git", Some(&Logins::HOST)).unwrap();
        assert_eq!(
            listed(),
            ["GitHub.com/hivevm/x.git=host", "github.com/hivevm/*=host"]
        );
        for (source, logins) in [
            ("github.com/*", Some(Logins::HOST)),
            ("github.com/a/b", Some(Logins::parse("absent").unwrap())),
            ("github.com/a/b", None),
        ] {
            let error = trust(&env, source, logins.as_ref()).unwrap_err();
            assert!(matches!(error, SettingsError::Refused(_)), "{error}");
        }
        trust(&env, "github.com/hivevm/x", None).unwrap();
        assert_eq!(listed(), ["github.com/hivevm/*=host"]);
        trust(&env, "github.com/hivevm/*", None).unwrap();
        assert_eq!(std::fs::read_to_string(home.file()).unwrap().trim(), "{}");
        // The whole list is set as JSON on the command line.
        let text = r#"{ "github.com/a/b": "none" }"#;
        assert_eq!(
            parse(LOGINS_TRUSTED, text),
            json!({ "github.com/a/b": "none" })
        );
        assert_eq!(parse(LOGINS_TRUSTED, "host"), json!("host"));
    }

    #[test]
    fn an_unknown_key_is_kept_and_named() {
        let home = Home::new("unknown");
        let env = home.env();
        home.write(r#"{ "later.key": [1] }"#);
        assert_eq!(Kept::read(&env).unwrap().unknown, ["later.key"]);
        change(&env, &set(START_CLAUDE, json!(false))).unwrap();
        let text = std::fs::read_to_string(home.file()).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap(),
            json!({ "later.key": [1], "start.claude": false })
        );
    }

    #[test]
    fn two_writers_lose_no_change() {
        let home = Home::new("writers");
        std::thread::scope(|scope| {
            for (key, value) in [
                (
                    START_CLONE_INTO,
                    (|i| json!(format!("/src/{i}"))) as fn(u16) -> Value,
                ),
                (TELEMETRY_OTLP, |i| json!(format!("http://host:{}", i + 1))),
            ] {
                let env = home.env();
                scope.spawn(move || {
                    for i in 0..50 {
                        change(&env, &set(key, value(i))).unwrap();
                        // The other writer changes its own key alone.
                        assert_eq!(Kept::read(&env).unwrap().value(key), value(i));
                    }
                });
            }
        });
    }

    // Verifies: OPS-telemetry-of-serve-and-workspaces API-settings-hold-without-restart
    #[test]
    fn a_workspace_gets_the_variables_of_the_telemetry_only_while_it_is_on() {
        let given = |settings: Value, exports: bool, env: &dyn Fn(&str) -> Option<String>| {
            let values = settings.as_object().unwrap().clone();
            let kept = Kept::from(Path::new("settings.json"), values).unwrap();
            let asked = Asked {
                exports,
                ..Asked::default()
            };
            kept.start("/src", asked, env).request.telemetry
        };
        let variables = |pairs: &[(&str, &str)]| {
            let pairs = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string()));
            pairs.collect::<BTreeMap<_, _>>()
        };
        let none = BTreeMap::new();
        let address = "http://172.17.0.1:4318";
        let on = json!({ "telemetry.otlp": "http://localhost:4318",
                         "telemetry.workspaces.endpoint": address });
        let all = variables(&[
            ("CLAUDE_CODE_ENABLE_TELEMETRY", "1"),
            ("CLAUDE_CODE_ENHANCED_TELEMETRY_BETA", "1"),
            ("OTEL_METRICS_EXPORTER", "otlp"),
            ("OTEL_LOGS_EXPORTER", "otlp"),
            ("OTEL_TRACES_EXPORTER", "otlp"),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "http/protobuf"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", address),
            ("OTEL_METRIC_EXPORT_INTERVAL", "10000"),
            ("OTEL_LOGS_EXPORT_INTERVAL", "5000"),
            ("OTEL_METRICS_INCLUDE_REPOSITORY", "true"),
        ]);
        assert_eq!(given(on.clone(), false, &|_| None), all);

        // Off, or without an address, a container gets none of them.
        let address_alone = json!({ "telemetry.workspaces.endpoint": address });
        assert_eq!(given(address_alone.clone(), false, &|_| None), none);
        let otlp_alone = json!({ "telemetry.otlp": "http://localhost:4318" });
        assert_eq!(given(otlp_alone, false, &|_| None), none);
        let disabled = |name: &str| (name == "OTEL_SDK_DISABLED").then(|| "true".to_string());
        assert_eq!(given(on.clone(), false, &disabled), none);
        // A variable or `brood serve --otlp` turns it on as well.
        let named =
            |name: &str| (name == "OTEL_EXPORTER_OTLP_ENDPOINT").then(|| "http://c".to_string());
        assert_eq!(given(address_alone.clone(), false, &named), all);
        assert_eq!(given(address_alone, true, &|_| None), all);

        // Each setting reaches its variable.
        let with = |changes: Value| {
            let mut settings = on.clone();
            let changes = changes.as_object().unwrap().clone();
            settings.as_object_mut().unwrap().extend(changes);
            given(settings, false, &|_| None)
        };
        let changed = with(json!({
            "telemetry.workspaces.protocol": "grpc", "telemetry.workspaces.metrics": false,
            "telemetry.workspaces.logs": false, "telemetry.workspaces.traces": false,
            "telemetry.workspaces.metricInterval": 60000, "claude.telemetryTraces": false,
            "claude.telemetryLogInterval": 2000, "claude.telemetryRepository": false,
        }));
        let expected = variables(&[
            ("CLAUDE_CODE_ENABLE_TELEMETRY", "1"),
            ("OTEL_METRICS_EXPORTER", "none"),
            ("OTEL_LOGS_EXPORTER", "none"),
            ("OTEL_TRACES_EXPORTER", "none"),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", address),
            ("OTEL_METRIC_EXPORT_INTERVAL", "60000"),
            ("OTEL_LOGS_EXPORT_INTERVAL", "2000"),
        ]);
        assert_eq!(changed, expected);
        // Without Claude Code's telemetry, nothing of Claude Code's is set.
        let without = with(json!({ "claude.telemetry": false }));
        assert_eq!(without.len(), 6);
        let own = [
            "CLAUDE_CODE_ENABLE_TELEMETRY",
            "CLAUDE_CODE_ENHANCED_TELEMETRY_BETA",
            "OTEL_LOGS_EXPORT_INTERVAL",
            "OTEL_METRICS_INCLUDE_REPOSITORY",
        ];
        assert!(own.iter().all(|name| !without.contains_key(*name)));
    }

    // Verifies: OPS-telemetry-of-serve-and-workspaces
    #[test]
    fn the_telemetry_of_the_workspaces_takes_no_secret_and_no_wrong_value() {
        for (key, wrong) in [
            (WORKSPACES_ENDPOINT, json!("http://me:secret@host:4318")),
            (WORKSPACES_ENDPOINT, json!("host:4318")),
            (WORKSPACES_ENDPOINT, json!("https:///v1")),
            (WORKSPACES_PROTOCOL, json!("http")),
            (WORKSPACES_PROTOCOL, Value::Null),
            (WORKSPACES_METRIC_INTERVAL, json!(999)),
            (CLAUDE_LOG_INTERVAL, json!("5000")),
            (CLAUDE_TELEMETRY, json!("1")),
        ] {
            assert!(kind(key).unwrap().check(&wrong).is_err(), "{key} {wrong}");
        }
        let address = json!("https://collector.example:4318");
        assert_eq!(kind(WORKSPACES_ENDPOINT).unwrap().check(&address), Ok(()));
        assert_eq!(parse(CLAUDE_LOG_INTERVAL, "2000"), json!(2000));
    }
}
