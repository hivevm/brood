//! The user's settings: one JSON file on the host, which gives options their defaults
//! (API-settings-file-with-program-keys). The file is an object of keys such as `start.claude`.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::git_config::{self, Git, Profile};
use crate::logins::{Defaults, GhDefault, Logins};
use crate::trust::{self, Trusted};
use crate::workspace::{Request, Settled};

pub const LOGINS_CLAUDE: &str = "logins.claude";
pub const LOGINS_GH: &str = "logins.gh";
pub const LOGINS_TRUSTED: &str = "logins.trusted";
pub const GIT_DEFAULT: &str = "git.default";
pub const GIT_PROFILES: &str = "git.profiles";
pub const START_CLAUDE: &str = "start.claude";
pub const START_GH: &str = "start.gh";
pub const START_CLONE_INTO: &str = "start.cloneInto";
pub const TELEMETRY_OTLP: &str = "telemetry.otlp";
pub const TELEMETRY_PROTOCOL: &str = "telemetry.protocol";
pub const TELEMETRY_METRICS: &str = "telemetry.metrics";
pub const TELEMETRY_LOGS: &str = "telemetry.logs";
pub const TELEMETRY_TRACES: &str = "telemetry.traces";
pub const TELEMETRY_METRIC_INTERVAL: &str = "telemetry.metricInterval";
pub const CLAUDE_TELEMETRY: &str = "claude.telemetry";
pub const CLAUDE_TRACES: &str = "claude.telemetryTraces";
pub const CLAUDE_LOG_INTERVAL: &str = "claude.telemetryLogInterval";
pub const CLAUDE_REPOSITORY: &str = "claude.telemetryRepository";
pub const CLAUDE_DATA_FOLDER: &str = "claude.dataFolder";

/// The protocols of OTLP, the built-in one first.
const PROTOCOLS: [&str; 3] = ["http/protobuf", "http/json", "grpc"];

/// What a setting takes, with its built-in value.
#[derive(Clone, Copy)]
enum Kind {
    /// One of the words, the first of them built in.
    Words(&'static [&'static str]),
    /// The trusted sources, each with the logins it gives a Git URL's Workspace.
    Trusted,
    Flag(bool),
    /// An absolute folder of the host, or `null`.
    Folder,
    /// The base URL of a collector, or `null`.
    Collector,
    Protocol,
    /// Milliseconds, at least 1000.
    Interval(u64),
    /// The choice of git a start without one makes: `host`, `none`, or a git profile's name
    /// (SEC-git-config-in-a-volume §2).
    Git,
    /// The git profiles, each by its name (SEC-git-config-in-a-volume §3).
    Profiles,
}

/// The topic a setting belongs to, of which the web UI shows each in a section of its own (§11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Claude,
    GitHub,
    Git,
    Sources,
    Telemetry,
}

impl Topic {
    /// The topic's word in the API's answer, and its section's in the web UI.
    pub fn name(self) -> &'static str {
        match self {
            Topic::Claude => "claude",
            Topic::GitHub => "github",
            Topic::Git => "git",
            Topic::Sources => "sources",
            Topic::Telemetry => "telemetry",
        }
    }
}

/// Every setting, with its topic (§2, §11, and OPS-one-collector-shown-per-signal §2).
const SETTINGS: &[(&str, Kind, Topic)] = &[
    (LOGINS_CLAUDE, Kind::Words(&["on", "off"]), Topic::Claude),
    (
        LOGINS_GH,
        Kind::Words(&["auto", "on", "off"]),
        Topic::GitHub,
    ),
    (LOGINS_TRUSTED, Kind::Trusted, Topic::Sources),
    (GIT_DEFAULT, Kind::Git, Topic::Git),
    (GIT_PROFILES, Kind::Profiles, Topic::Git),
    (START_CLAUDE, Kind::Flag(true), Topic::Claude),
    (START_GH, Kind::Flag(true), Topic::GitHub),
    (START_CLONE_INTO, Kind::Folder, Topic::Sources),
    (TELEMETRY_OTLP, Kind::Collector, Topic::Telemetry),
    (TELEMETRY_PROTOCOL, Kind::Protocol, Topic::Telemetry),
    (TELEMETRY_METRICS, Kind::Flag(true), Topic::Telemetry),
    (TELEMETRY_LOGS, Kind::Flag(true), Topic::Telemetry),
    (TELEMETRY_TRACES, Kind::Flag(true), Topic::Telemetry),
    (
        TELEMETRY_METRIC_INTERVAL,
        Kind::Interval(60000),
        Topic::Telemetry,
    ),
    (CLAUDE_TELEMETRY, Kind::Flag(true), Topic::Claude),
    (CLAUDE_TRACES, Kind::Flag(true), Topic::Claude),
    (CLAUDE_LOG_INTERVAL, Kind::Interval(5000), Topic::Claude),
    (CLAUDE_REPOSITORY, Kind::Flag(true), Topic::Claude),
    (CLAUDE_DATA_FOLDER, Kind::Folder, Topic::Claude),
];

impl Kind {
    fn built_in(self) -> Value {
        match self {
            Kind::Words(words) => words[0].into(),
            Kind::Trusted | Kind::Profiles => Map::new().into(),
            Kind::Git => "host".into(),
            Kind::Flag(value) => value.into(),
            Kind::Folder | Kind::Collector => Value::Null,
            Kind::Protocol => PROTOCOLS[0].into(),
            Kind::Interval(value) => value.into(),
        }
    }

    /// `value` as a refusal names it: the git profiles not at all, which may hold what a user
    /// pasted by mistake, such as a private key (SEC-git-config-in-a-volume §3).
    fn shown(self, value: &Value) -> String {
        match self {
            Kind::Profiles => "that object".into(),
            _ => value.to_string(),
        }
    }

    /// What is wrong with `value`, where it is not allowed. A profile an older Brood wrote is no
    /// choice (SEC-logins-host-or-none §6, §14).
    fn check(self, value: &Value) -> Result<(), String> {
        let allowed = match (self, value) {
            (Kind::Words(words), value) => value.as_str().is_some_and(|t| words.contains(&t)),
            (Kind::Flag(_), value) => value.is_boolean(),
            (Kind::Protocol, value) => value.as_str().is_some_and(|t| PROTOCOLS.contains(&t)),
            (Kind::Interval(_), value) => value.as_u64().is_some_and(|ms| ms >= 1000),
            (_, Value::Null) => true,
            (Kind::Folder, Value::String(path)) => path.starts_with('/'),
            (Kind::Collector, Value::String(url)) => is_base_url(url, &["http://"]),
            _ => false,
        };
        let takes = match self {
            Kind::Trusted => return trusted(value).map(|_| ()),
            Kind::Profiles => return git_config::profiles_of(value).map(|_| ()),
            Kind::Git => {
                return value
                    .as_str()
                    .ok_or("it takes host, none, or a git profile's name".to_string())
                    .and_then(|text| Git::parse(text).map_err(|e| e.to_string()))
                    .map(|_| ());
            }
            Kind::Words(words) => {
                return allowed
                    .then_some(())
                    .ok_or(format!("it takes {}", words.join(" or ")));
            }
            Kind::Flag(_) => "it takes true or false",
            Kind::Folder => "it takes an absolute folder of the host",
            Kind::Collector => {
                "it takes a base URL such as http://localhost:4318, without a user or a query"
            }
            Kind::Protocol => "it takes http/protobuf, http/json, or grpc",
            Kind::Interval(_) => "it takes milliseconds, at least 1000",
        };
        allowed.then_some(()).ok_or(takes.into())
    }
}

/// A URL of one of `schemes`, with nothing that can hold a secret (§5).
fn is_base_url(url: &str, schemes: &[&str]) -> bool {
    let rest = schemes.iter().find_map(|scheme| after_scheme(url, scheme));
    rest.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
        && !url.contains(|c: char| c.is_whitespace() || c.is_control() || "@?#".contains(c))
}

/// What follows `scheme` in `url`, where `url` begins with it in any case.
fn after_scheme<'a>(url: &'a str, scheme: &str) -> Option<&'a str> {
    let (start, rest) = url.split_at_checked(scheme.len())?;
    start.eq_ignore_ascii_case(scheme).then_some(rest)
}

/// The trusted sources `value` holds, or what is wrong with it, such as an entry of an older Brood
/// that names a profile (SEC-logins-host-or-none §14).
fn trusted(value: &Value) -> Result<Vec<Trusted>, String> {
    let entries = value.as_object().ok_or(
        "it takes an object that gives each source, such as github.com/hivevm/brood or \
         github.com/hivevm/*, host or none, or host:claude or host:gh",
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
        let logins = logins
            .as_str()
            .ok_or_else(|| format!("'{source}' takes host or none"))?;
        let logins = Logins::parse(logins).map_err(|e| format!("'{source}': {e}"))?;
        list.push(Trusted {
            source: source.clone(),
            logins,
        });
    }
    Ok(list)
}

fn kind(key: &str) -> Option<Kind> {
    SETTINGS
        .iter()
        .find(|(k, ..)| *k == key)
        .map(|(_, v, _)| *v)
}

/// Why the settings were not read or not changed.
#[derive(Debug, PartialEq, Eq)]
pub enum SettingsError {
    /// The change names an unknown key or a value not allowed; the file is as it was.
    Refused(String),
    /// The file cannot be read or written, or holds what is not allowed.
    File(String),
    /// The change removes a git profile that `git.default` or a container names; the file is as it
    /// was (SEC-git-config-in-a-volume §15).
    InUse(String),
    /// The change removes a git profile, and the engine could not say which containers name it;
    /// the file is as it was.
    Unasked(String),
    /// The change removes a git profile, and the engine was not asked which containers name it;
    /// the file is as it was, and the caller asks the engine and changes again.
    AsksEngine(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(why)
            | Self::File(why)
            | Self::InUse(why)
            | Self::Unasked(why)
            | Self::AsksEngine(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for SettingsError {}

/// A setting as `brood settings` and the API list it (§7, §8).
#[derive(Debug, PartialEq, Eq)]
pub struct Listed {
    pub key: &'static str,
    pub value: Value,
    /// The topic the key belongs to (§11).
    pub topic: Topic,
    /// `built-in`, `file`, or the name of the variable that wins over both, which only
    /// `telemetry.otlp` has (OPS-one-collector-shown-per-signal §1, §2).
    pub from: String,
}

/// What a call asks of a start, where it names it.
#[derive(Debug, Default)]
pub struct Asked {
    /// The folder to clone into; an empty one means the volume.
    pub into: Option<OsString>,
    pub claude: Option<bool>,
    pub gh: Option<bool>,
    /// The collector `brood serve --otlp` names, which wins over the variable and the file.
    pub otlp: Option<String>,
    pub request: Request,
}

/// What a start does, with the settings in place of what the call does not name.
#[derive(Debug)]
pub struct Start {
    pub into: Option<PathBuf>,
    /// What the call asked, with the settings' `start.claude` and `start.gh` where it named none.
    pub request: Request,
    pub filled: Filled,
}

impl Start {
    /// The request and what the settings filled in, as a start takes them.
    pub fn settled(self) -> Settled {
        Settled {
            request: self.request,
            filled: self.filled,
        }
    }
}

/// What the settings fill in of a start beside the call's request. None of it protects the host
/// (§4).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filled {
    /// The logins a local folder gets where the call names none
    /// (SEC-logins-host-or-none §7).
    pub default_logins: Defaults,
    /// The sources whose Git URLs get logins where the call names none
    /// (SEC-logins-host-or-none §14).
    pub trusted: Vec<Trusted>,
    /// The choice of git of a start that names none, `git.default`
    /// (SEC-git-config-in-a-volume §2).
    pub git_default: Git,
    /// The git profiles, of which a start mounts the one it chose
    /// (SEC-git-config-in-a-volume §3, §9).
    pub git_profiles: BTreeMap<String, Profile>,
    /// The host folder the settings clone Git URLs into, where the clones of other repositories
    /// lie or come to lie.
    pub clones_in: Option<PathBuf>,
    /// The folder of the Workspaces' folders of Claude Code's data, where `claude.dataFolder`
    /// names one (OPS-claude-data-kept-per-workspace §1).
    pub claude_data: Option<PathBuf>,
    /// The variables by which the Workspace's software sends telemetry, in a new container
    /// (OPS-one-collector-shown-per-signal §8).
    pub telemetry: BTreeMap<String, String>,
    /// The port of the host's loopback where the collector listens, which the brood daemon holds
    /// for the container (OPS-one-collector-shown-per-signal §9).
    pub collector_port: Option<u16>,
    /// The folder to clone into is the setting's, not the call's: a URL that runs from the volume
    /// stays there (§2).
    pub into_is_default: bool,
}

/// The logins a start without a choice gives, and what gives them.
#[derive(Debug, PartialEq, Eq)]
pub struct Usual {
    pub logins: Logins,
    /// The trusted source that gives a Git URL's logins.
    pub trusted: Option<String>,
    /// Why a local folder gets `gh`'s login or not, where `logins.gh` is `auto`.
    pub by_remote: Option<String>,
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
                    // One trusted entry is mended alone, the others kept.
                    let one = match kind {
                        Kind::Trusted => {
                            ", or `brood logins trust <source> <choice>` or `brood logins untrust \
                             <source>` mends one entry"
                        }
                        _ => "",
                    };
                    SettingsError::File(format!(
                        "{}: {key} is {}; {why}. `brood settings --unset {key}` takes it \
                         back{one}",
                        file.display(),
                        kind.shown(value)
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
            .map(|(key, _, topic)| {
                let (value, from) = self.effective(key, env);
                Listed {
                    key,
                    value,
                    topic: *topic,
                    from,
                }
            })
            .collect()
    }

    /// The value of `key` and where it comes from: the variable of the collector, the file, or the
    /// built-in value. No variable sets another key (§3, OPS-one-collector-shown-per-signal §2).
    fn effective(&self, key: &str, env: &dyn Fn(&str) -> Option<String>) -> (Value, String) {
        let variable = (key == TELEMETRY_OTLP)
            .then(|| otlp_variable(env))
            .flatten();
        match variable {
            Some((name, value)) => (value, name.to_string()),
            None if self.values.contains_key(key) => (self.value(key), "file".into()),
            None => (self.value(key), "built-in".into()),
        }
    }

    /// The logins of a local folder that names none: `logins.claude` and `logins.gh`
    /// (SEC-logins-host-or-none §7).
    pub fn defaults(&self) -> Defaults {
        let gh = match self.text(LOGINS_GH).as_deref() {
            Some("on") => GhDefault::On,
            Some("off") => GhDefault::Off,
            _ => GhDefault::Auto,
        };
        Defaults {
            claude: self.text(LOGINS_CLAUDE).as_deref() != Some("off"),
            gh,
        }
    }

    /// The choice of git of a start that names none (SEC-git-config-in-a-volume §2).
    pub fn git_default(&self) -> Git {
        self.text(GIT_DEFAULT)
            .and_then(|text| Git::parse(&text).ok())
            .unwrap_or_default()
    }

    /// The folder of the Workspaces' folders of Claude Code's data: `claude.dataFolder`, else its
    /// default (OPS-claude-data-kept-per-workspace §1).
    pub fn claude_data_folder(
        &self,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<PathBuf, crate::CoreError> {
        let set = self.text(CLAUDE_DATA_FOLDER).map(PathBuf::from);
        crate::claude_data::folder_of(set.as_deref(), env)
    }

    /// The git profiles, each by its name (SEC-git-config-in-a-volume §3).
    pub fn git_profiles(&self) -> BTreeMap<String, Profile> {
        git_config::profiles_of(&self.value(GIT_PROFILES)).unwrap_or_default()
    }

    /// The trusted sources, which give a Git URL's Workspace its logins
    /// (SEC-logins-host-or-none §14).
    pub fn trusted(&self) -> Vec<Trusted> {
        trusted(&self.value(LOGINS_TRUSTED)).unwrap_or_default()
    }

    /// The logins a new Workspace gets where its start names none, and what gives them: the
    /// trusted source of the Git URL `url`; or, for the local folder `folder`, the sentence of
    /// `logins.gh` `auto` (SEC-logins-host-or-none §2, §18). A clone that Brood does not know
    /// gets none all the same.
    pub fn usual_logins(&self, url: Option<&str>, folder: Option<&Path>) -> Usual {
        let Some(url) = url else {
            let (logins, by_remote) = self.defaults().of_folder(folder);
            return Usual {
                logins,
                trusted: None,
                by_remote,
            };
        };
        let trusted = self.trusted();
        let entry = trust::matching(&trusted, url);
        Usual {
            logins: entry.map_or(Logins::NONE, |entry| entry.logins.clone()),
            trusted: entry.map(|entry| entry.source.clone()),
            by_remote: None,
        }
    }

    /// The telemetry of `brood serve` and of each new Workspace: the collector that `flag`
    /// (`brood serve --otlp`), then `OTEL_EXPORTER_OTLP_ENDPOINT`, then `telemetry.otlp` names,
    /// with the protocol, the signals, and the interval of the file. `None` where none names one, or
    /// `OTEL_SDK_DISABLED` is `true`. A URL whose scheme is not `http` is refused by the name of what
    /// gave it (OPS-one-collector-shown-per-signal §1, §2).
    pub fn telemetry(
        &self,
        flag: Option<&str>,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Option<Telemetry>, String> {
        let set = |name: &str| env(name).filter(|v| !v.trim().is_empty());
        if set("OTEL_SDK_DISABLED").is_some_and(|v| v.trim().eq_ignore_ascii_case("true")) {
            return Ok(None);
        }
        let endpoint = "OTEL_EXPORTER_OTLP_ENDPOINT";
        let (url, from) = match (flag, set(endpoint)) {
            (Some(url), _) => (url.to_string(), "--otlp"),
            (None, Some(url)) => (url, endpoint),
            (None, None) => match self.text(TELEMETRY_OTLP) {
                Some(url) => (url, TELEMETRY_OTLP),
                None => return Ok(None),
            },
        };
        let url = url.trim().to_string();
        if !after_scheme(&url, "http://").is_some_and(|rest| !rest.is_empty()) {
            return Err(format!(
                "{from} names '{url}'; Brood sends to an http:// URL alone"
            ));
        }
        let on = |key| self.value(key) == Value::Bool(true);
        Ok(Some(Telemetry {
            collector: url,
            protocol: self
                .value(TELEMETRY_PROTOCOL)
                .as_str()
                .unwrap_or(PROTOCOLS[0])
                .to_string(),
            metrics: on(TELEMETRY_METRICS),
            logs: on(TELEMETRY_LOGS),
            traces: on(TELEMETRY_TRACES),
            metric_interval: self
                .value(TELEMETRY_METRIC_INTERVAL)
                .as_u64()
                .unwrap_or(60000),
        }))
    }

    /// The variables by which the software of a Workspace sends telemetry of its own, and the port
    /// of the host's loopback the brood daemon holds for it (OPS-one-collector-shown-per-signal §8,
    /// §9).
    fn telemetry_of_workspaces(
        &self,
        telemetry: &Telemetry,
    ) -> (BTreeMap<String, String>, Option<u16>) {
        let (endpoint, port) = container_address(&telemetry.collector, &telemetry.protocol);
        let exporter = |on: bool| if on { "otlp" } else { "none" }.to_string();
        let mut variables = BTreeMap::from([
            ("OTEL_EXPORTER_OTLP_ENDPOINT", endpoint),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", telemetry.protocol.clone()),
            ("OTEL_METRICS_EXPORTER", exporter(telemetry.metrics)),
            ("OTEL_LOGS_EXPORTER", exporter(telemetry.logs)),
            ("OTEL_TRACES_EXPORTER", exporter(telemetry.traces)),
            (
                "OTEL_METRIC_EXPORT_INTERVAL",
                telemetry.metric_interval.to_string(),
            ),
        ]);
        let on = |key| self.value(key) == Value::Bool(true);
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
        let variables = variables.into_iter();
        let variables = variables.map(|(name, value)| (name.to_string(), value));
        (variables.collect(), port)
    }

    /// The folder a start of `source` clones into, and whether the setting `start.cloneInto` gave
    /// it: the one the call names, where it names one, and an empty one is the volume; else the
    /// setting's, for a Git URL alone, and else none, which is the volume
    /// (ARC-workspace-paths-and-clone-targets §5).
    pub fn clone_into(&self, source: &str, asked: Option<&OsStr>) -> (Option<PathBuf>, bool) {
        if let Some(asked) = asked {
            return (
                Some(asked).filter(|i| !i.is_empty()).map(PathBuf::from),
                false,
            );
        }
        let kept = self.text(START_CLONE_INTO);
        let kept = kept
            .filter(|_| crate::git::is_url(source))
            .map(PathBuf::from);
        let given = kept.is_some();
        (kept, given)
    }

    /// The start of `source`: what the call names, and the settings for the rest (§3). They never
    /// give what protects the host, which `asked.request` alone holds (§4); the trusted sources are
    /// matched once the clone is known.
    pub(crate) fn start(
        &self,
        source: &str,
        asked: Asked,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Start {
        let Asked {
            into,
            claude,
            gh,
            otlp,
            mut request,
        } = asked;
        let mut filled = Filled::default();
        // A collector named wrongly gives a Workspace none, as `brood serve` refuses it.
        if let Ok(Some(telemetry)) = self.telemetry(otlp.as_deref(), env) {
            (filled.telemetry, filled.collector_port) = self.telemetry_of_workspaces(&telemetry);
        }
        filled.default_logins = self.defaults();
        filled.trusted = self.trusted();
        filled.git_default = self.git_default();
        filled.git_profiles = self.git_profiles();
        filled.clones_in = self.text(START_CLONE_INTO).map(PathBuf::from);
        filled.claude_data = self.text(CLAUDE_DATA_FOLDER).map(PathBuf::from);
        let (into, is_default) = self.clone_into(source, into.as_deref());
        filled.into_is_default = is_default;
        request.with_claude =
            claude.unwrap_or_else(|| self.value(START_CLAUDE) == Value::Bool(true));
        request.with_gh = gh.unwrap_or_else(|| self.value(START_GH) == Value::Bool(true));
        Start {
            into,
            request,
            filled,
        }
    }
}

/// Where and what Brood sends, for `brood serve` and the Workspaces alike
/// (OPS-one-collector-shown-per-signal §1, §2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Telemetry {
    /// The base URL of the collector, as the host reaches it.
    pub collector: String,
    /// One of `PROTOCOLS`.
    pub protocol: String,
    pub metrics: bool,
    pub logs: bool,
    pub traces: bool,
    /// In milliseconds.
    pub metric_interval: u64,
}

/// The collector at `url` as a container reaches it, and the port of the host's loopback that the
/// brood daemon holds for it: `http://localhost:<port>` for a collector on the host's loopback,
/// the port the URL's or that of `protocol`; else the URL as it stands
/// (OPS-one-collector-shown-per-signal §9).
fn container_address(url: &str, protocol: &str) -> (String, Option<u16>) {
    let rest = after_scheme(url, "http://").unwrap_or(url);
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let authority = &authority[authority.rfind('@').map_or(0, |at| at + 1)..];
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => {
            let (host, after) = v6.split_once(']').unwrap_or((v6, ""));
            (host, after.strip_prefix(':'))
        }
        None => match authority.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    let loopback = host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    let port = match port {
        None if protocol == "grpc" => Some(4317),
        None => Some(4318),
        Some(port) => port.parse::<u16>().ok(),
    };
    match port.filter(|_| loopback) {
        Some(port) => (format!("http://localhost:{port}"), Some(port)),
        None => (url.to_string(), None),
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
    let name = "OTEL_EXPORTER_OTLP_ENDPOINT";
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
}

/// The value `text` gives the setting `key`, as `brood settings <key> <value>` takes it.
pub fn parse(key: &str, text: &str) -> Value {
    match (kind(key), text) {
        (Some(Kind::Flag(_)), "true") => true.into(),
        (Some(Kind::Flag(_)), "false") => false.into(),
        (Some(Kind::Interval(_)), text) => text.parse::<u64>().map_or(text.into(), Value::from),
        (Some(Kind::Trusted | Kind::Profiles), text) => {
            serde_json::from_str(text).unwrap_or_else(|_| text.into())
        }
        _ => text.into(),
    }
}

/// Changes the settings `changes` names, all or none; `None` takes one back to its built-in value.
/// The file is replaced whole, under a lock (§1).
pub fn change(
    env: &dyn Fn(&str) -> Option<String>,
    changes: &[(String, Option<Value>)],
) -> Result<Kept, SettingsError> {
    change_naming(env, changes, Named::NotAsked)
}

/// What the engine said of the containers whose labels name a git profile, each with its
/// Workspace, at a change of the settings (SEC-git-config-in-a-volume §15).
#[derive(Clone, Debug)]
pub enum Named {
    /// The engine was not asked: a change that removes a git profile is refused with
    /// [`SettingsError::AsksEngine`], and the caller asks it and changes again.
    NotAsked,
    Asked(Vec<(String, String)>),
    /// The engine could not say why.
    Failed(String),
}

/// Changes the settings as [`change`] does, where `named` holds what the engine said of the
/// containers that name a git profile. Whether the change removes one is decided under the lock, by
/// the file as it is: one that `git.default` or a container names stays, and one the engine was
/// not asked of, or could not say, too. A `git.default` that names no git profile of the same
/// change is refused. Under `brood/git`, the file of each changed git profile whose folder is there
/// is written, and a removed one's folder goes (§6, §8, §9; SEC-git-config-in-a-volume §15, §17).
pub fn change_naming(
    env: &dyn Fn(&str) -> Option<String>,
    changes: &[(String, Option<Value>)],
    named: Named,
) -> Result<Kept, SettingsError> {
    for (key, value) in changes {
        let kind = kind(key).ok_or_else(|| {
            let keys: Vec<&str> = SETTINGS.iter().map(|(k, ..)| *k).collect();
            SettingsError::Refused(format!(
                "no setting is named '{key}'; there are {}",
                keys.join(", ")
            ))
        })?;
        if let Some(value) = value {
            kind.check(value).map_err(|why| {
                SettingsError::Refused(format!("{key} cannot be {}: {why}", kind.shown(value)))
            })?;
            // Where Claude Code's data lies is judged against the host's folders
            // (OPS-claude-data-kept-per-workspace §1).
            if key == CLAUDE_DATA_FOLDER
                && let Some(folder) = value.as_str()
                && let Some(why) = crate::claude_data::refused_folder(Path::new(folder), env)
            {
                return Err(SettingsError::Refused(format!(
                    "{key} cannot be {value}: {why}"
                )));
            }
        }
    }
    update(env, |values| {
        let of = |values: &Map<String, Value>| {
            Kept {
                values: values.clone(),
                unknown: Vec::new(),
            }
            .git_profiles()
        };
        // Each name the file holds, also where a hand changed it into what is not allowed.
        let names = |values: &Map<String, Value>| -> BTreeSet<String> {
            values
                .get(GIT_PROFILES)
                .and_then(Value::as_object)
                .map(|o| o.keys().cloned().collect())
                .unwrap_or_default()
        };
        let before = names(values);
        for (key, value) in changes {
            match value {
                Some(value) => values.insert(key.clone(), value.clone()),
                None => values.remove(key),
            };
        }
        let now = of(values);
        let default = Kept {
            values: values.clone(),
            unknown: Vec::new(),
        }
        .git_default();
        // A file whose git.profiles went wrong by hand reads as none, which no change of another
        // key acts on: only a change of git.profiles then removes or writes a git profile.
        let names_key = |key: &str| changes.iter().any(|(k, _)| k == key);
        let parses = values
            .get(GIT_PROFILES)
            .is_none_or(|v| git_config::profiles_of(v).is_ok());
        let touches = names_key(GIT_PROFILES) || parses;
        let gone = before.iter().filter(|n| touches && !now.contains_key(*n));
        for gone in gone {
            if default == Git::Profile(gone.clone()) {
                return Err(SettingsError::InUse(format!(
                    "git profile '{gone}' is in use by {GIT_DEFAULT}, so {GIT_PROFILES} keeps it; \
                     set {GIT_DEFAULT} to another choice first"
                )));
            }
            let named = match &named {
                Named::Asked(named) => named,
                Named::NotAsked => {
                    return Err(SettingsError::AsksEngine(format!(
                        "the change removes git profile '{gone}', so brood must ask the engine \
                         which containers name it"
                    )));
                }
                Named::Failed(why) => {
                    return Err(SettingsError::Unasked(format!(
                        "git profile '{gone}' is kept, since brood cannot ask the engine which \
                         containers name it: {why}"
                    )));
                }
            };
            let by: Vec<String> = named
                .iter()
                .filter(|(profile, _)| profile == gone)
                .map(|(_, workspace)| format!("the container of '{workspace}'"))
                .collect();
            if !by.is_empty() {
                return Err(SettingsError::InUse(format!(
                    "git profile '{gone}' is in use by {}, so {GIT_PROFILES} keeps it; `brood rm` \
                     the container, or `brood rebuild <name> --git <choice>`, first",
                    by.join(" and ")
                )));
            }
        }
        if let Git::Profile(name) = &default
            && (names_key(GIT_DEFAULT) || names_key(GIT_PROFILES))
            && !now.contains_key(name)
        {
            return Err(SettingsError::Refused(format!(
                "{GIT_DEFAULT} names '{name}', and {GIT_PROFILES} holds no git profile of that \
                 name"
            )));
        }
        // Written under the lock and before the settings file, so that a fault of theirs leaves
        // the settings file as it was. Only the files a container from before the volume binds are
        // written: a Workspace with the volume reads a change at its next start
        // (SEC-git-config-in-a-volume §12, §17).
        if !touches {
            return Ok(());
        }
        git_config::write_bound_profiles(env, &before, &now)
            .map_err(|e| SettingsError::File(e.to_string()))
    })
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
    //! Verifies: API-settings-file-with-program-keys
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
    fn each_key_stands_with_its_built_in_value_and_its_topic() {
        use Topic::*;
        let listed: Vec<_> = with(json!({}))
            .list(&|_| None)
            .into_iter()
            .map(|l| (l.key, l.value, l.topic))
            .collect();
        let expected = [
            ("logins.claude", json!("on"), Claude),
            ("logins.gh", json!("auto"), GitHub),
            ("logins.trusted", json!({}), Sources),
            ("git.default", json!("host"), Git),
            ("git.profiles", json!({}), Git),
            ("start.claude", json!(true), Claude),
            ("start.gh", json!(true), GitHub),
            ("start.cloneInto", Value::Null, Sources),
            ("telemetry.otlp", Value::Null, Telemetry),
            ("telemetry.protocol", json!("http/protobuf"), Telemetry),
            ("telemetry.metrics", json!(true), Telemetry),
            ("telemetry.logs", json!(true), Telemetry),
            ("telemetry.traces", json!(true), Telemetry),
            ("telemetry.metricInterval", json!(60000), Telemetry),
            ("claude.telemetry", json!(true), Claude),
            ("claude.telemetryTraces", json!(true), Claude),
            ("claude.telemetryLogInterval", json!(5000), Claude),
            ("claude.telemetryRepository", json!(true), Claude),
            ("claude.dataFolder", Value::Null, Claude),
        ];
        assert_eq!(listed, expected);
    }

    /// A value of `kind` other than its built-in one, and allowed beside the others.
    fn changed(kind: Kind, home: &Path) -> Value {
        match kind {
            Kind::Words(words) => json!(words[words.len() - 1]),
            Kind::Trusted => json!({ "example.com/team/*": "host" }),
            Kind::Flag(built_in) => json!(!built_in),
            Kind::Folder => json!(home.join("folder").display().to_string()),
            Kind::Collector => json!("http://localhost:4318"),
            Kind::Protocol => json!("grpc"),
            Kind::Interval(built_in) => json!(built_in + 1000),
            Kind::Git => json!("none"),
            Kind::Profiles => json!({ "work": { "name": "Me", "email": "me@work" } }),
        }
    }

    #[test]
    fn a_change_of_each_key_leaves_each_key_of_another_topic_as_it_was() {
        let home = Home::new("topics");
        let env = home.env();
        let values = |kept: &Kept| -> Vec<(&str, Value, Topic)> {
            let listed = kept.list(&|_| None).into_iter();
            listed.map(|l| (l.key, l.value, l.topic)).collect()
        };
        for (key, kind, topic) in SETTINGS {
            // Every key set, to a value of its own, then this one changed.
            let all: Map<String, Value> = SETTINGS
                .iter()
                .map(|(k, kind, _)| (k.to_string(), changed(*kind, &home.0)))
                .collect();
            home.write(&Value::Object(all).to_string());
            let before = values(&Kept::read(&env).unwrap());
            // No container names a git profile here.
            let named = Named::Asked(Vec::new());
            let after = change_naming(&env, &set(key, kind.built_in()), named).unwrap();
            let after = values(&after);
            assert_ne!(before, after, "{key} changed nothing");
            for (old, new) in before.iter().zip(&after) {
                if old.2 != *topic {
                    assert_eq!(old, new, "a change of {key}");
                }
            }
        }
    }

    #[test]
    fn a_value_of_claude_code_github_or_git_names_nothing_of_another_of_the_three() {
        let home = Home::new("apart");
        let env = |name: &str| {
            let root = home.0.display().to_string();
            match name {
                "HOME" => Some(root),
                "XDG_CONFIG_HOME" => Some(format!("{root}/.config")),
                _ => None,
            }
        };
        let root = home.0.display().to_string();
        let refused = [
            // A key of git names a login or gh.
            set(GIT_DEFAULT, json!("gh")),
            set(GIT_DEFAULT, json!("claude")),
            set(
                GIT_PROFILES,
                json!({ "gh": { "name": "Me", "email": "me@x" } }),
            ),
            set(
                GIT_PROFILES,
                json!({ "claude": { "name": "Me", "email": "me@x" } }),
            ),
            // A key of GitHub or of the logins names a git profile.
            set(LOGINS_GH, json!("work")),
            set(LOGINS_CLAUDE, json!("work")),
            // The data folder of Claude Code names gh's folder or that of the git profiles.
            set(CLAUDE_DATA_FOLDER, json!(format!("{root}/.config/gh"))),
            set(
                CLAUDE_DATA_FOLDER,
                json!(format!("{root}/.config/brood/git")),
            ),
        ];
        home.write(r#"{ "git.profiles": { "work": { "name": "Me", "email": "me@work" } } }"#);
        for changes in refused {
            let error = change(&env, &changes).unwrap_err();
            assert!(matches!(error, SettingsError::Refused(_)), "{changes:?}");
        }
        let kept = Kept::read(&env).unwrap();
        assert_eq!(kept.value(GIT_DEFAULT), json!("host"));
        assert_eq!(kept.value(CLAUDE_DATA_FOLDER), Value::Null);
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
        assert!(!kept.request.with_claude && kept.filled.into_is_default);
        assert_eq!(kept.into.as_deref(), Some(Path::new("/src")));
        // Verifies: OPS-programs-installed-from-host-copies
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
        assert!(named.request.with_claude && !named.filled.into_is_default);
        assert_eq!(named.into.as_deref(), Some(Path::new("/other")));
        assert_eq!(
            all.start(url, asked(""), &|_| None).into,
            None,
            "the volume"
        );
        // A local folder is cloned nowhere.
        let folder = all.start("/src/a", Asked::default(), &|_| None);
        assert_eq!(folder.into, None);
        assert!(!folder.filled.into_is_default);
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
        for (name, value, shown) in [
            ("OTEL_SDK_DISABLED", "true", Value::Null),
            (
                "OTEL_EXPORTER_OTLP_ENDPOINT",
                "http://me:secret@host:1/x?key=secret",
                json!("http://host:1/x"),
            ),
        ] {
            let env = move |asked: &str| (asked == name).then(|| value.to_string());
            assert_eq!(listed(&env), (shown, name.to_string()));
        }
        // A variable of one signal alone is not read (OPS-one-collector-shown-per-signal §1).
        let logs = |asked: &str| {
            (asked == "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT").then(|| "http://host:2".to_string())
        };
        assert_eq!(listed(&logs), (json!("http://kept:4318"), "file".into()));
        let built_in = with(json!({})).list(&none);
        assert!(
            built_in.iter().all(|l| l.from == "built-in"),
            "{built_in:?}"
        );
    }

    // Verifies: API-settings-file-with-program-keys
    #[test]
    fn a_git_url_gets_nothing_that_protects_the_host_from_the_settings() {
        // Every setting there is, set.
        let values: Map<String, Value> = SETTINGS
            .iter()
            .map(|(key, kind, _)| {
                let value = match kind {
                    Kind::Words(words) => json!(words[words.len() - 1]),
                    Kind::Trusted => json!({ "example.com/team/*": "host" }),
                    Kind::Flag(built_in) => json!(!built_in),
                    Kind::Folder => json!("/src"),
                    Kind::Collector => json!("http://localhost:4318"),
                    Kind::Protocol => json!("grpc"),
                    Kind::Interval(_) => json!(60000),
                    Kind::Git => json!("work"),
                    Kind::Profiles => json!({ "work": { "name": "Me", "email": "me@work" } }),
                };
                (key.to_string(), value)
            })
            .collect();
        let kept = with(Value::Object(values));
        let settled = kept
            .start("https://example.com/a.git", Asked::default(), &|_| None)
            .settled();
        assert_eq!(settled.logins_of_url(), Logins::NONE);
        let none = |_: &str| None;
        let sent = kept.telemetry(None, &none).unwrap().unwrap();
        let (telemetry, collector_port) = kept.telemetry_of_workspaces(&sent);
        assert_eq!(
            settled,
            Settled {
                request: Request::default(),
                filled: Filled {
                    into_is_default: true,
                    default_logins: Defaults::NONE,
                    trusted: kept.trusted(),
                    // A choice of git, which protects the host from no Git URL's Definition.
                    git_default: Git::Profile("work".into()),
                    git_profiles: kept.git_profiles(),
                    clones_in: Some("/src".into()),
                    claude_data: Some("/src".into()),
                    telemetry,
                    collector_port,
                },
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

    // Verifies: SEC-logins-host-or-none API-settings-file-with-program-keys
    #[test]
    fn a_profile_an_older_brood_wrote_is_a_value_not_allowed() {
        let home = Home::new("older-profiles");
        let env = home.env();
        // Read, the file is refused by its key.
        home.write(r#"{ "logins.trusted": { "example.com/team/*": "host:gh,work:claude" } }"#);
        let error = Kept::read(&env).unwrap_err().to_string();
        let file = home.file().display().to_string();
        for said in [file.as_str(), LOGINS_TRUSTED, "keeps no profiles"] {
            assert!(error.contains(said), "{said}: {error}");
        }
        assert!(
            error.contains("`brood logins untrust <source>` mends one entry"),
            "{error}"
        );
        home.write("{}");
        let value = json!({ "example.com/b": "host:claude,work:gh" });
        let error = change(&env, &set(LOGINS_TRUSTED, value)).unwrap_err();
        assert!(error.to_string().contains("keeps no profiles"), "{error}");
    }

    #[test]
    fn a_change_not_allowed_changes_nothing() {
        let home = Home::new("refused");
        let env = home.env();
        for (key, value) in [
            ("start.unknown", json!(true)),
            ("logins.default", json!("host")),
            ("logins.default", json!(null)),
            (LOGINS_CLAUDE, json!("host")),
            (LOGINS_CLAUDE, json!(true)),
            (LOGINS_CLAUDE, json!("auto")),
            (LOGINS_GH, json!("host:gh")),
            (LOGINS_GH, json!("Auto")),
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

    // Verifies: SEC-logins-host-or-none API-settings-file-with-program-keys
    #[test]
    fn the_logins_of_a_folder_are_two_keys_and_logins_default_is_unknown() {
        let home = Home::new("login-keys");
        let env = home.env();
        let of = |kept: &Kept, key: &str| {
            let listed = kept.list(&|_| None);
            let found = listed.into_iter().find(|l| l.key == key);
            found.map(|l| (l.value, l.from))
        };
        let built_in = |value: &str| Some((json!(value), "built-in".to_string()));
        for text in ["{}", r#"{ "logins.default": "none" }"#] {
            home.write(text);
            let kept = Kept::read(&env).unwrap();
            assert_eq!(of(&kept, LOGINS_CLAUDE), built_in("on"), "{text}");
            assert_eq!(of(&kept, LOGINS_GH), built_in("auto"), "{text}");
            assert_eq!(of(&kept, "logins.default"), None, "{text}");
            assert_eq!(kept.defaults(), Defaults::default(), "{text}");
            let unknown: &[&str] = if text == "{}" {
                &[]
            } else {
                &["logins.default"]
            };
            assert_eq!(kept.unknown, unknown, "{text}");
        }
        // A change of one key leaves the other, and the unknown one, as it was.
        change(&env, &set(LOGINS_CLAUDE, json!("off"))).unwrap();
        change(&env, &set(LOGINS_GH, json!("on"))).unwrap();
        let kept = Kept::read(&env).unwrap();
        let file = "file".to_string();
        assert_eq!(of(&kept, LOGINS_CLAUDE), Some((json!("off"), file.clone())));
        assert_eq!(of(&kept, LOGINS_GH), Some((json!("on"), file)));
        change(&env, &[(LOGINS_GH.into(), None)]).unwrap();
        let kept = Kept::read(&env).unwrap();
        assert_eq!(of(&kept, LOGINS_CLAUDE).unwrap().0, json!("off"));
        assert_eq!(of(&kept, LOGINS_GH), built_in("auto"));
        assert_eq!(kept.unknown, ["logins.default"]);
        // Neither the CLI nor the API sets the old key, and the file stays as it is.
        let before = std::fs::read_to_string(home.file()).unwrap();
        for value in [json!("host"), json!("none")] {
            let error = change(&env, &set("logins.default", value)).unwrap_err();
            assert!(matches!(error, SettingsError::Refused(_)), "{error}");
        }
        assert_eq!(std::fs::read_to_string(home.file()).unwrap(), before);
    }

    // Verifies: SEC-logins-host-or-none
    #[test]
    fn gh_follows_a_github_remote_where_logins_gh_is_auto_and_never_for_a_git_url() {
        let repo =
            std::env::temp_dir().join(format!("brood-settings-remote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let remote = |url: &str| {
            let config = format!("[remote \"origin\"]\n\turl = {url}\n");
            std::fs::write(repo.join(".git/config"), config).unwrap();
        };
        let usual = |kept: &Kept, url: Option<&str>| {
            let usual = kept.usual_logins(url, Some(&repo));
            (usual.logins.to_string(), usual.by_remote)
        };
        let auto = with(json!({}));
        remote("git@github.com:me/x.git");
        let (logins, why) = usual(&auto, None);
        assert_eq!(logins, "host");
        assert!(why.unwrap().contains("origin (git@github.com:me/x.git)"));
        remote("https://gitlab.com/me/x.git");
        let (logins, why) = usual(&auto, None);
        assert_eq!(logins, "host:claude");
        assert!(why.unwrap().contains("no GitHub remote"));
        // `on` and `off` ask no remote.
        let on = with(json!({ "logins.gh": "on", "logins.claude": "off" }));
        assert_eq!(usual(&on, None), ("host:gh".into(), None));
        let off = with(json!({ "logins.gh": "off" }));
        remote("https://github.com/me/x");
        assert_eq!(usual(&off, None), ("host:claude".into(), None));
        // A Git URL gets no login by either key.
        let all = with(json!({ "logins.gh": "on", "logins.claude": "on" }));
        let url = "https://github.com/me/x.git";
        assert_eq!(usual(&all, Some(url)), ("none".into(), None));
        assert_eq!(usual(&auto, Some(url)), ("none".into(), None));
        let settled = all.start(url, Asked::default(), &|_| None).settled();
        assert_eq!(settled.logins_of_url(), Logins::NONE);
        let _ = std::fs::remove_dir_all(repo);
    }

    // Verifies: API-settings-file-with-program-keys SEC-logins-host-or-none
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

    // Verifies: SEC-git-config-in-a-volume API-settings-file-with-program-keys
    #[test]
    fn git_profiles_are_set_whole_no_file_follows_and_one_in_use_stays() {
        let home = Home::new("git-profiles");
        let env = home.env();
        let brood = home.0.join(".config/brood/git");
        // The folder of a git profile that a container from before the volume binds
        // (SEC-git-config-in-a-volume §17).
        let bound = |name: &str| {
            std::fs::create_dir_all(brood.join(name)).unwrap();
            std::fs::write(brood.join(name).join("config"), "bound").unwrap();
        };
        let text = r#"{ "work": { "name": "Me", "email": "me@work" }, "play": { "name": "Me", "email": "me@play" } }"#;
        let both = parse(GIT_PROFILES, text);
        assert_eq!(both["work"]["email"], "me@work");
        change(&env, &set(GIT_PROFILES, both.clone())).unwrap();
        // A change makes no folder of a git profile: a Workspace reads it at its next start (§12).
        assert!(!brood.exists());
        bound("work");
        bound("play");
        // A changed git profile's file is written anew where a container from before binds it, in
        // the same change, and a removed one's folder goes.
        let work = json!({ "work": { "name": "Other", "email": "me@work" } });
        let nobody = || Named::Asked(Vec::new());
        change_naming(&env, &set(GIT_PROFILES, work.clone()), nobody()).unwrap();
        let file = std::fs::read_to_string(brood.join("work/config")).unwrap();
        assert!(file.contains("\"Other\""), "{file}");
        assert!(!brood.join("play").exists());
        // git.default names a git profile of the same change, or is refused naming both keys.
        let error = change(&env, &set(GIT_DEFAULT, json!("play"))).unwrap_err();
        assert!(matches!(error, SettingsError::Refused(_)), "{error}");
        for said in [GIT_DEFAULT, GIT_PROFILES, "'play'"] {
            assert!(error.to_string().contains(said), "{said}: {error}");
        }
        change(
            &env,
            &[
                (GIT_PROFILES.into(), Some(both.clone())),
                (GIT_DEFAULT.into(), Some(json!("play"))),
            ],
        )
        .unwrap();
        assert_eq!(
            Kept::read(&env).unwrap().git_default(),
            Git::Profile("play".into())
        );
        // A git profile that git.default names stays, and so does one a container names.
        let error = change(&env, &set(GIT_PROFILES, work.clone())).unwrap_err();
        assert!(matches!(error, SettingsError::InUse(_)), "{error}");
        for said in ["'play'", GIT_DEFAULT] {
            assert!(error.to_string().contains(said), "{said}: {error}");
        }
        change(&env, &set(GIT_DEFAULT, json!("none"))).unwrap();
        let named = [("play".to_string(), "alpha".to_string())];
        let error = change_naming(
            &env,
            &set(GIT_PROFILES, work.clone()),
            Named::Asked(named.to_vec()),
        )
        .unwrap_err();
        assert!(matches!(error, SettingsError::InUse(_)), "{error}");
        for said in ["'play'", "the container of 'alpha'"] {
            assert!(error.to_string().contains(said), "{said}: {error}");
        }
        // Where the engine cannot say, a git profile is not removed, but one is added.
        let failed = || Named::Failed("down".into());
        let error = change_naming(&env, &set(GIT_PROFILES, work.clone()), failed());
        assert!(matches!(error, Err(SettingsError::Unasked(_))), "{error:?}");
        // Unasked, the engine is asked for first; and a change that removes none needs it not.
        let error = change(&env, &set(GIT_PROFILES, work.clone()));
        assert!(
            matches!(error, Err(SettingsError::AsksEngine(_))),
            "{error:?}"
        );
        assert!(
            Kept::read(&env)
                .unwrap()
                .git_profiles()
                .contains_key("play")
        );
        let three = json!({
            "work": { "name": "Me", "email": "me@work" },
            "play": { "name": "Me", "email": "me@play" },
            "home": { "name": "Me", "email": "me@home" },
        });
        change(&env, &set(GIT_PROFILES, three.clone())).unwrap();
        bound("play");
        bound("home");
        change_naming(
            &env,
            &set(GIT_PROFILES, work.clone()),
            Named::Asked(Vec::new()),
        )
        .unwrap();
        assert!(!brood.join("play").exists());
        // Whether a change removes one is the file's to say, as it is, also where another key of
        // it holds what is not allowed.
        change(&env, &set(GIT_PROFILES, three)).unwrap();
        bound("home");
        let mut values = read_object(&home.file()).unwrap();
        values.insert(START_CLAUDE.into(), json!("maybe"));
        write_whole(&home.file(), &values).unwrap();
        let error = change(&env, &set(GIT_PROFILES, work.clone()));
        assert!(
            matches!(error, Err(SettingsError::AsksEngine(_))),
            "{error:?}"
        );
        let named = Named::Asked(vec![("home".to_string(), "beta".to_string())]);
        let error = change_naming(&env, &set(GIT_PROFILES, work), named);
        assert!(matches!(error, Err(SettingsError::InUse(_))), "{error:?}");
        assert!(brood.join("home/config").is_file());
    }

    // Verifies: SEC-git-config-in-a-volume API-settings-file-with-program-keys
    #[test]
    fn a_change_of_another_key_leaves_the_git_profiles_of_a_faulty_file_alone() {
        let home = Home::new("git-faulty");
        let env = home.env();
        change(
            &env,
            &set(
                GIT_PROFILES,
                json!({ "work": { "name": "Me", "email": "me@work" } }),
            ),
        )
        .unwrap();
        // The folder a container from before the volume binds (SEC-git-config-in-a-volume §17).
        let work = home.0.join(".config/brood/git/work/config");
        std::fs::create_dir_all(work.parent().unwrap()).unwrap();
        std::fs::write(&work, "bound").unwrap();
        let mut values = read_object(&home.file()).unwrap();
        values[GIT_PROFILES]["bad"] = json!({ "name": "" });
        write_whole(&home.file(), &values).unwrap();
        let error = change(&env, &set(START_CLAUDE, json!(false))).unwrap_err();
        assert!(
            matches!(&error, SettingsError::File(why) if why.contains("one fault is left")),
            "{error:?}"
        );
        // git.default that names a git profile of the faulty file refuses no change of another key.
        let mut values = read_object(&home.file()).unwrap();
        values.insert(GIT_DEFAULT.into(), json!("work"));
        write_whole(&home.file(), &values).unwrap();
        let error = change(&env, &set(START_GH, json!(false))).unwrap_err();
        assert!(matches!(&error, SettingsError::File(_)), "{error:?}");
        assert!(work.is_file());
        // Mended, any change writes a bound git profile's file anew by its text.
        let mut values = read_object(&home.file()).unwrap();
        values[GIT_PROFILES].as_object_mut().unwrap().remove("bad");
        write_whole(&home.file(), &values).unwrap();
        std::fs::remove_file(&work).unwrap();
        change(&env, &set(START_GH, json!(true))).unwrap();
        assert!(work.is_file());
        assert_eq!(
            read_object(&home.file()).unwrap()[START_CLAUDE],
            json!(false)
        );
    }

    // Verifies: SEC-git-config-in-a-volume API-settings-file-with-program-keys
    #[test]
    fn a_key_of_git_names_no_login_and_no_wrong_git_profile() {
        let home = Home::new("git-refused");
        let env = home.env();
        let private = "-----BEGIN OPENSSH PRIVATE KEY-----\nabc\n-----END OPENSSH PRIVATE KEY-----";
        for (key, value) in [
            (GIT_DEFAULT, json!("claude")),
            (GIT_DEFAULT, json!("gh")),
            (GIT_DEFAULT, json!("host:gh")),
            (GIT_DEFAULT, json!(true)),
            (
                GIT_PROFILES,
                json!({ "gh": { "name": "Me", "email": "me@x" } }),
            ),
            (
                GIT_PROFILES,
                json!({ "work": { "name": "", "email": "me@x" } }),
            ),
            (
                GIT_PROFILES,
                json!({ "work": { "name": "Me", "email": "a\u{7}b" } }),
            ),
            (
                GIT_PROFILES,
                json!({ "work": { "name": "Me", "email": "me@x", "signingKey": private } }),
            ),
            (LOGINS_CLAUDE, json!("work")),
            (LOGINS_GH, json!("work")),
            (LOGINS_TRUSTED, json!({ "github.com/a/b": "work" })),
        ] {
            let error = change(&env, &set(key, value.clone())).unwrap_err();
            assert!(
                matches!(error, SettingsError::Refused(_)),
                "{key} {value}: {error}"
            );
            assert!(!error.to_string().contains("abc"), "{error}");
        }
        assert!(!home.file().exists());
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

    // Verifies: OPS-one-collector-shown-per-signal API-settings-file-with-program-keys G-39
    #[test]
    fn a_workspace_gets_the_variables_of_the_telemetry_only_while_it_is_on() {
        let given = |settings: Value, otlp: Option<&str>, env: &dyn Fn(&str) -> Option<String>| {
            let values = settings.as_object().unwrap().clone();
            let kept = Kept::from(Path::new("settings.json"), values).unwrap();
            let asked = Asked {
                otlp: otlp.map(String::from),
                ..Asked::default()
            };
            let filled = kept.start("/src", asked, env).filled;
            (filled.telemetry, filled.collector_port)
        };
        let variables = |pairs: &[(&str, &str)]| {
            let pairs = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string()));
            pairs.collect::<BTreeMap<_, _>>()
        };
        let none = (BTreeMap::new(), None);
        let on = json!({ "telemetry.otlp": "http://127.0.0.1:4318" });
        let all = variables(&[
            ("CLAUDE_CODE_ENABLE_TELEMETRY", "1"),
            ("CLAUDE_CODE_ENHANCED_TELEMETRY_BETA", "1"),
            ("OTEL_METRICS_EXPORTER", "otlp"),
            ("OTEL_LOGS_EXPORTER", "otlp"),
            ("OTEL_TRACES_EXPORTER", "otlp"),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "http/protobuf"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318"),
            ("OTEL_METRIC_EXPORT_INTERVAL", "60000"),
            ("OTEL_LOGS_EXPORT_INTERVAL", "5000"),
            ("OTEL_METRICS_INCLUDE_REPOSITORY", "true"),
        ]);
        assert_eq!(
            given(on.clone(), None, &|_| None),
            (all.clone(), Some(4318))
        );

        // Off, a container gets none of them.
        assert_eq!(given(json!({}), None, &|_| None), none);
        let disabled = |name: &str| (name == "OTEL_SDK_DISABLED").then(|| "true".to_string());
        assert_eq!(given(on.clone(), None, &disabled), none);
        // A variable or `brood serve --otlp` turns it on as well, and wins over the file.
        let named = |name: &str| {
            (name == "OTEL_EXPORTER_OTLP_ENDPOINT").then(|| "http://localhost:4318".to_string())
        };
        assert_eq!(given(json!({}), None, &named), (all.clone(), Some(4318)));
        let flag = Some("http://localhost:4318");
        assert_eq!(given(json!({}), flag, &|_| None), (all.clone(), Some(4318)));
        // A collector named wrongly gives none.
        assert_eq!(given(on.clone(), Some("https://x:4318"), &|_| None), none);

        // Each setting reaches its variable.
        let with = |changes: Value| {
            let mut settings = on.clone();
            let changes = changes.as_object().unwrap().clone();
            settings.as_object_mut().unwrap().extend(changes);
            given(settings, None, &|_| None).0
        };
        let changed = with(json!({
            "telemetry.protocol": "grpc", "telemetry.metrics": false,
            "telemetry.logs": false, "telemetry.traces": false,
            "telemetry.metricInterval": 10000, "claude.telemetryTraces": false,
            "claude.telemetryLogInterval": 2000, "claude.telemetryRepository": false,
        }));
        let expected = variables(&[
            ("CLAUDE_CODE_ENABLE_TELEMETRY", "1"),
            ("OTEL_METRICS_EXPORTER", "none"),
            ("OTEL_LOGS_EXPORTER", "none"),
            ("OTEL_TRACES_EXPORTER", "none"),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
            // The URL names its port, which holds for gRPC too.
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318"),
            ("OTEL_METRIC_EXPORT_INTERVAL", "10000"),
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

    // Verifies: OPS-one-collector-shown-per-signal G-39
    #[test]
    fn no_variable_of_the_host_sets_the_protocol_the_signals_or_claude_codes_keys() {
        let kept = with(json!({ "telemetry.otlp": "http://kept:4318",
                                "telemetry.protocol": "http/json", "telemetry.logs": false }));
        // As a shell set up for Claude Code sets them.
        let vars: &[(&str, &str)] = &[
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
            ("OTEL_METRICS_EXPORTER", "none"),
            ("OTEL_LOGS_EXPORTER", "otlp"),
            ("OTEL_TRACES_EXPORTER", "none"),
            ("OTEL_METRIC_EXPORT_INTERVAL", "1000"),
            ("CLAUDE_CODE_ENABLE_TELEMETRY", "0"),
            ("CLAUDE_CODE_ENHANCED_TELEMETRY_BETA", "0"),
            ("OTEL_LOGS_EXPORT_INTERVAL", "1000"),
            ("OTEL_METRICS_INCLUDE_REPOSITORY", "false"),
            ("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "http://traces:4318"),
            ("OTEL_EXPORTER_OTLP_METRICS_PROTOCOL", "grpc"),
        ];
        let env = |name: &str| {
            let found = vars.iter().find(|(k, _)| *k == name);
            found.map(|(_, v)| v.to_string())
        };
        let listed = kept.list(&env);
        assert!(
            listed
                .iter()
                .all(|l| ["file", "built-in"].contains(&l.from.as_str())),
            "{listed:?}"
        );
        assert_eq!(kept.list(&env), kept.list(&|_| None));
        assert_eq!(
            kept.telemetry(None, &env).unwrap(),
            Some(Telemetry {
                collector: "http://kept:4318".into(),
                protocol: "http/json".into(),
                metrics: true,
                logs: false,
                traces: true,
                metric_interval: 60000,
            })
        );
        // A container gets what the file says, whatever the host's variables say.
        let given = |env: &dyn Fn(&str) -> Option<String>| {
            kept.start("/src", Asked::default(), env).filled.telemetry
        };
        assert_eq!(given(&env), given(&|_| None));
        assert_eq!(given(&env)["CLAUDE_CODE_ENABLE_TELEMETRY"], "1");
    }

    // Verifies: OPS-one-collector-shown-per-signal
    #[test]
    fn the_collector_is_named_by_the_flag_the_variable_and_the_file_and_only_over_http() {
        let kept = with(json!({ "telemetry.otlp": "http://file:4318" }));
        let endpoint = |url: &'static str| {
            move |name: &str| (name == "OTEL_EXPORTER_OTLP_ENDPOINT").then(|| url.to_string())
        };
        let collector = |flag: Option<&str>, env: &dyn Fn(&str) -> Option<String>| {
            kept.telemetry(flag, env).map(|t| t.map(|t| t.collector))
        };
        let var = endpoint("http://var:4318");
        assert_eq!(
            collector(Some("http://flag:4318"), &var),
            Ok(Some("http://flag:4318".into()))
        );
        assert_eq!(collector(None, &var), Ok(Some("http://var:4318".into())));
        assert_eq!(
            collector(None, &|_| None),
            Ok(Some("http://file:4318".into()))
        );
        assert_eq!(with(json!({})).telemetry(None, &|_| None), Ok(None));
        for (flag, env, from) in [
            (
                Some("https://flag:4318"),
                &endpoint("http://var") as &dyn Fn(&str) -> _,
                "--otlp",
            ),
            (
                None,
                &endpoint("https://var:4318"),
                "OTEL_EXPORTER_OTLP_ENDPOINT",
            ),
            (
                None,
                &endpoint("collector:4318"),
                "OTEL_EXPORTER_OTLP_ENDPOINT",
            ),
        ] {
            let error = collector(flag, env).unwrap_err();
            assert!(
                error.starts_with(from) && error.contains("http://"),
                "{error}"
            );
        }
    }

    // Verifies: OPS-one-collector-shown-per-signal G-39
    #[test]
    fn a_container_reaches_a_collector_of_the_hosts_loopback_at_its_own_localhost() {
        for (url, protocol, address, port) in [
            (
                "http://localhost:4318",
                "http/protobuf",
                "http://localhost:4318",
                Some(4318),
            ),
            (
                "http://LOCALHOST",
                "http/json",
                "http://localhost:4318",
                Some(4318),
            ),
            (
                "http://127.0.0.1",
                "grpc",
                "http://localhost:4317",
                Some(4317),
            ),
            (
                "http://127.1.2.3:9000/otel",
                "grpc",
                "http://localhost:9000",
                Some(9000),
            ),
            (
                "http://[::1]:4319",
                "http/protobuf",
                "http://localhost:4319",
                Some(4319),
            ),
            ("http://[::1]", "grpc", "http://localhost:4317", Some(4317)),
            (
                "http://collector:4318",
                "grpc",
                "http://collector:4318",
                None,
            ),
            (
                "http://192.168.1.2:4318",
                "grpc",
                "http://192.168.1.2:4318",
                None,
            ),
            (
                "http://[fe80::1]:4318",
                "grpc",
                "http://[fe80::1]:4318",
                None,
            ),
            (
                "http://localhost.example:4318",
                "grpc",
                "http://localhost.example:4318",
                None,
            ),
        ] {
            let found = container_address(url, protocol);
            assert_eq!(found, (address.to_string(), port), "{url} {protocol}");
        }
    }

    // Verifies: OPS-one-collector-shown-per-signal
    #[test]
    fn the_telemetry_takes_no_secret_and_no_wrong_value() {
        for (key, wrong) in [
            (TELEMETRY_OTLP, json!("https://collector.example:4318")),
            (TELEMETRY_OTLP, json!("http://me:secret@host:4318")),
            (TELEMETRY_PROTOCOL, json!("http")),
            (TELEMETRY_PROTOCOL, Value::Null),
            (TELEMETRY_METRIC_INTERVAL, json!(999)),
            (TELEMETRY_METRICS, json!("none")),
            (CLAUDE_LOG_INTERVAL, json!("5000")),
            (CLAUDE_TELEMETRY, json!("1")),
        ] {
            assert!(kind(key).unwrap().check(&wrong).is_err(), "{key} {wrong}");
        }
        // The keys of the Workspaces' own collector are gone, and kept as unknown.
        let kept = with(json!({ "telemetry.workspaces.endpoint": "http://172.17.0.1:4318" }));
        assert_eq!(kept.unknown, ["telemetry.workspaces.endpoint"]);
        assert_eq!(parse(CLAUDE_LOG_INTERVAL, "2000"), json!(2000));
    }
}
