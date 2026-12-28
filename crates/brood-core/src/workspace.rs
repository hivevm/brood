//! Workspaces: their names (ARC-workspace-paths-and-clone-targets), their start from a Definition
//! through the Backend (API-definition-subset-grown-by-adrs), and their record as container
//! labels with the current one in a file (ARC-record-labels-in-one-module).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use brood_devcontainer::{Command, Definition, DefinitionError, Origin};

use crate::aside::Aside;
use crate::bounded::Budget;
use crate::claude::{Login, Shared};
use crate::clones::{self, Provenance};
use crate::git::{self, Target};
use crate::host_access::{self, Allowed, HostAccess};
use crate::host_copy::{Copies, Program};
use crate::ids::HostIds;
use crate::labels::{NAME_LABEL, SOURCE_LABEL, exposed_text};
use crate::logins::{Logins, Source};
use crate::mount_rules::{Checking, Own, reaches_clones};
use crate::own_volume::Kind;
use crate::phases::{Outcome, Phase, Progress};
use crate::settings::Filled;
use crate::trust;
use crate::{Backend, ContainerSpec, CoreError};
use crate::{build, features};

/// The label that holds the resolved remote user and environment
/// (API-definition-subset-grown-by-adrs §7).
pub const METADATA_LABEL: &str = "devcontainer.metadata";
/// The variable that names the collector in a container.
const COLLECTOR_VARIABLE: &str = "OTEL_EXPORTER_OTLP_ENDPOINT";

/// The longest name a Workspace may have (ARC-workspace-paths-and-clone-targets §6).
const MAX_NAME: usize = 63;

/// What the container runs, so that it keeps running without a command of the image's: it waits
/// for `SIGTERM` and ends at once on it, as the reference implementation's default does.
pub(crate) const KEEP_RUNNING: &str = "echo Container started\n\
                            trap \"exit 0\" 15\n\
                            while sleep 1 & wait $!; do :; done";

fn refuse(message: String) -> CoreError {
    CoreError::Workspace(message)
}

/// Checks a Workspace name against ARC-workspace-paths-and-clone-targets §6 and returns it.
pub fn checked_name(name: &str) -> Result<String, CoreError> {
    let first_ok = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric());
    let rest_ok = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !first_ok || !rest_ok || name.len() > MAX_NAME {
        return Err(refuse(format!(
            "'{name}' is no Workspace name: a name starts with a letter or a digit, holds only \
             letters, digits, '.', '_', and '-', and has at most {MAX_NAME} characters; rename \
             the folder"
        )));
    }
    Ok(name.to_string())
}

/// The name of a Workspace from a local folder: the folder's name (§2).
pub fn name_of_folder(folder: &Path) -> Result<String, CoreError> {
    let name = folder
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| refuse(format!("{} names no folder", folder.display())))?;
    checked_name(name)
}

/// The name of a Ticket Workspace: `<repo>--<ticket>`, the ticket's file name without its
/// extension (§3).
pub fn ticket_name(repo: &str, ticket: &Path) -> Result<String, CoreError> {
    let stem = ticket
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| refuse(format!("{} names no ticket file", ticket.display())))?;
    checked_name(&format!("{repo}--{stem}"))
}

/// A source checked to start as a Workspace: its name, its source (an absolute path, or the URL
/// of a clone in the volume), its resolved Definition, and the logins it gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub name: String,
    pub source: String,
    pub definition: Definition,
    pub logins: Shared,
    /// The choice `logins` come from, which the label of a new container names.
    pub choice: Logins,
    /// What the list of trusted sources did to the choice.
    pub trust: Trust,
    /// What Brood brings into the Workspace from this host's copies.
    pub programs: Programs,
    /// Why no new container is made of it: a mount that reaches the clones of other repositories
    /// (SEC-logins-host-or-none-chosen §17). One made before keeps its mounts.
    pub reaches_clones: Option<String>,
    /// What its Definition, of a Git URL, reaches of the host beyond what the request allows: no
    /// new container is made of it then (SEC-host-access-asked-each-start §5).
    pub host_access: Option<HostAccess>,
    /// The kind of its source, and the host folder its host command runs in.
    pub kind: SourceKind,
    /// What the user asked of the start, whole: `start` hands a request on as one value, so that
    /// no source's path copies its flags one by one.
    pub request: Request,
    /// What the settings filled in beside the request.
    pub filled: Filled,
    /// Where the host's display is read from: by the variables of the caller that made the plan.
    pub display_reader: crate::display::Reader,
    /// The host user's IDs, which the remote user takes where the source is bound from a host
    /// folder (ARC-host-ids-for-remote-user §1); `None` off Linux and for root.
    pub host_ids: Option<HostIds>,
    /// What the home's rule needs to judge the container that exists
    /// (SEC-home-via-workspace-and-logins §5).
    pub held: crate::home::Held,
    /// The host's files of git's configuration, which a start writes anew into the volume of a
    /// container with it, or into the copy of a container from before the volume
    /// (SEC-git-config-in-a-volume §6, §17).
    pub git_copy: crate::git_config::HostCopy,
    /// The variables of git a new container gets (SEC-git-config-in-a-volume §9, §11).
    pub git_given: crate::git_config::Given,
}

/// The kind of a plan's source: a local folder, or a Git URL cloned into a host folder or into the
/// volume (ARC-workspace-paths-and-clone-targets §5). Each holds the host folder that the host
/// command runs in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// A local folder the user named, where the host command runs.
    Folder(PathBuf),
    /// The clone of a Git URL in this host folder, where the host command runs. Without its
    /// container it is a local folder.
    HostClone(PathBuf),
    /// The clone of a Git URL in the volume, which `up` gives to the remote user of each new
    /// container (ARC-git-urls-cloned-by-helper §7). The host command runs in the user's `home`.
    VolumeClone { home: Option<PathBuf> },
}

impl SourceKind {
    /// Whether the source came from a Git URL, cloned into the volume or into a host folder.
    pub fn from_url(&self) -> bool {
        !matches!(self, Self::Folder(_))
    }

    /// Whether the source is a clone in the volume.
    pub fn in_volume(&self) -> bool {
        matches!(self, Self::VolumeClone { .. })
    }

    /// Whether the source is the clone of a Git URL in a host folder.
    pub fn on_host(&self) -> bool {
        matches!(self, Self::HostClone(_))
    }

    /// Where the host command runs: the source folder, or the user's home for a clone in the
    /// volume.
    pub fn host_folder(&self) -> Option<&Path> {
        match self {
            Self::Folder(folder) | Self::HostClone(folder) => Some(folder),
            Self::VolumeClone { home } => home.as_deref(),
        }
    }
}

impl Plan {
    /// The git configuration a new container of the plan gets: the call's, else `git.default`
    /// (SEC-git-config-in-a-volume §2).
    pub fn git(&self) -> crate::git_config::Git {
        git_of(&self.request, &self.filled)
    }
}

/// The choice of git of a start: the call's, else the settings' `git.default`
/// (SEC-git-config-in-a-volume §2).
fn git_of(request: &Request, filled: &Filled) -> crate::git_config::Git {
    request
        .git
        .clone()
        .unwrap_or_else(|| filled.git_default.clone())
}

/// The host's copies of the programs Brood brings into a Workspace; `None` for one it does not
/// bring, or that this host can keep no copy of. They decide which of the Definition's Features
/// are left out (OPS-programs-current-from-host-copies §12, §13).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Programs {
    pub claude: Option<Copies>,
    pub gh: Option<Copies>,
}

impl Programs {
    /// Those a new container of `definition` gets, of the ones it has a Feature for. `gh` is
    /// loaded here where the host lacks it, since a failure keeps the Feature.
    async fn brought<B: Backend>(
        &self,
        backend: &B,
        definition: &Definition,
        progress: Progress<'_>,
    ) -> Result<Vec<Program>, CoreError> {
        let asked = |p: Program| {
            let mut features = definition.features.iter();
            features.any(|f| f.reference.key() == p.feature())
        };
        let mut brought = Vec::new();
        if let Some(claude) = &self.claude
            && asked(Program::Claude)
            && claude.can_bring().await
        {
            brought.push(Program::Claude);
        }
        if let Some(gh) = &self.gh
            && asked(Program::Gh)
        {
            let image = backend.image(&definition.image).await?.unwrap_or_default();
            if let Ok(platform) = crate::gh::platform(&image.architecture)
                && gh
                    .get(platform, || progress(Phase::LoadingGh))
                    .await
                    .is_ok()
            {
                brought.push(Program::Gh);
            }
        }
        Ok(brought)
    }
}

/// What gave a new Workspace's logins where the call names none, as a sentence: the list of
/// trusted sources for a Git URL, or a GitHub remote for a local folder
/// (SEC-logins-host-or-none-chosen §14, §16, §17, §18).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Trust {
    /// Nothing: a choice of the call, a URL that no entry matches, or a folder whose `logins.gh`
    /// is not `auto`.
    #[default]
    Unasked,
    /// `logins.gh` `auto` gave a local folder `gh`'s login by its GitHub remote, or none without
    /// one.
    ByRemote(String),
    /// An entry gives the Workspace its logins.
    Given(String),
    /// An entry matches, and the Workspace gets none.
    Withheld(String),
}

impl Trust {
    /// `error`, the refusal of a Definition for its logins, with why a matching entry gave none.
    pub(crate) fn explain(&self, error: CoreError) -> CoreError {
        match self {
            Self::Withheld(why) => match error {
                CoreError::Logins { logins, message } => CoreError::Logins {
                    logins,
                    message: format!("{message}. Here, {why}"),
                },
                other => refuse(format!("{other}. Here, {why}")),
            },
            _ => error,
        }
    }
}

/// The logins a Workspace of the Git URL `url` gets: those the call names, else those of the
/// trusted source that matches, where Brood knows the clone as one it made from that URL, else none
/// (SEC-logins-host-or-none-chosen §2, §17).
fn logins_of_url(settled: &Settled, url: &str, origin: Provenance) -> (Logins, Trust) {
    let entry = match &settled.request.logins {
        Some(named) => return (named.clone(), Trust::Unasked),
        None => trust::matching(&settled.filled.trusted, url),
    };
    let Some(entry) = entry else {
        return (settled.logins_of_url(), Trust::Unasked);
    };
    let source = &entry.source;
    if entry.logins == Logins::NONE {
        let why = format!(
            "the trusted source {source} gives no login; --logins gives one for this start"
        );
        return (Logins::NONE, Trust::Withheld(why));
    }
    let given = said(&entry.logins);
    match origin {
        Provenance::Recorded => (
            entry.logins.clone(),
            Trust::Given(format!("the trusted source {source} gives {given}")),
        ),
        Provenance::Unwritten(why) => (
            Logins::NONE,
            Trust::Withheld(format!(
                "the trusted source {source} gives {given} only to a clone on record, and brood \
                 could not write the record: {why}. Read its definition, and name --logins"
            )),
        ),
        Provenance::Unknown => (
            Logins::NONE,
            Trust::Withheld(format!(
                "the trusted source {source} gives {given} only to a clone that brood made and \
                 recorded, and it has no record of this one: an older brood made it, it was moved, \
                 or its .git/config was changed since. Move it away, and brood clones it anew; or \
                 read its definition, and name --logins"
            )),
        ),
    }
}

/// The logins of `choice`, which gives one at least, as a part of a sentence.
fn said(choice: &Logins) -> String {
    if choice.claude == choice.gh {
        return "the logins of the host".to_string();
    }
    let given = Login::ALL.into_iter().filter(|login| choice.gives(*login));
    let each: Vec<String> = given
        .map(|login| format!("the {} login of the host", login.name()))
        .collect();
    each.join(" and ")
}

/// The folder of Claude Code's data that `claude.dataFolder` names, else its default
/// (OPS-claude-data-kept-per-workspace §1).
fn data_folder(filled: &Filled, env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = filled.claude_data.clone();
    set.or_else(|| crate::claude_data::default_folder(env))
}

/// Checks, before any call to the engine, that `folder` can start as a Workspace: it is a
/// folder, its name keeps the rules, its Definition holds only what Brood interprets, and it
/// leaves room for the host's logins (SEC-logins-host-or-none-chosen §3). `env` answers
/// `${localEnv:...}` and names the host's folders.
pub fn plan(folder: &Path, env: &dyn Fn(&str) -> Option<String>) -> Result<Plan, CoreError> {
    let settled = Settled::default();
    let chosen = settled.logins_of_folder(folder);
    plan_folder(folder, env, SourceKind::Folder, settled, chosen)
}

/// `plan` with the settings of `settled`.
#[cfg(test)]
pub(crate) fn plan_settled(
    folder: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    settled: Settled,
) -> Result<Plan, CoreError> {
    let chosen = settled.logins_of_folder(folder);
    plan_folder(folder, env, SourceKind::Folder, settled, chosen)
}

/// The folder that a start of the local folder `folder` records as its Workspace's source, or why
/// it starts none: one spelling per folder, so that a trailing slash, `..`, or a symbolic link
/// names the same source.
pub fn source_folder(folder: &Path) -> Result<PathBuf, CoreError> {
    let source = crate::paths::existing(folder)
        .map_err(|e| refuse(format!("{} is no folder: {e}", folder.display())))?;
    if !source.is_dir() {
        return Err(refuse(format!("{} is no folder", source.display())));
    }
    Ok(source)
}

/// `plan` for `request`, with the logins of `chosen`; `kind` tells a clone of a Git URL from a
/// folder the user named, by the folder (SEC-logins-host-or-none-chosen §1, §2).
fn plan_folder(
    folder: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    kind: fn(PathBuf) -> SourceKind,
    settled: Settled,
    chosen: (Logins, Trust),
) -> Result<Plan, CoreError> {
    plan_read(read_source(folder)?, env, kind, settled, chosen)
}

/// `plan_folder`, with the folder read within `budget`.
async fn plan_folder_within(
    budget: &Budget,
    folder: &Path,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    kind: fn(PathBuf) -> SourceKind,
    settled: Settled,
    chosen: (Logins, Trust),
) -> Result<Plan, CoreError> {
    let read = budget.read(folder, read_source).await?;
    let (prepared, definition) = prepare(read, env, kind, settled, chosen)?;
    let source = prepared.source.clone();
    let owned = prepared.checking(env).owned();
    let (definition, checked) = owned
        .check_within(budget, &source, definition, Some(&source))
        .await?;
    Ok(prepared.planned(env, definition, checked))
}

/// What a plan reads of the folder `folder`: its source folder, and the files of its Definition or
/// why they cannot be read, with the file the refusal names.
type SourceRead = (
    PathBuf,
    Result<String, CoreError>,
    Result<brood_devcontainer::Files, (PathBuf, DefinitionError)>,
);

/// What a plan reads of `folder`, `SourceRead`: the folder and the name as `start_steps::named`
/// gives them, which the start preview gives too.
fn read_source(folder: &Path) -> Result<SourceRead, CoreError> {
    let named = crate::start_steps::named(crate::start_steps::Source::Folder(folder));
    let source = named.folder?.unwrap_or_else(|| folder.to_path_buf());
    let name = named.name;
    let files = brood_devcontainer::read_files(&source).map_err(|e| {
        let file = brood_devcontainer::find(&source).unwrap_or_else(|_| source.clone());
        (file, e)
    });
    Ok((source, name, files))
}

/// The plan of what `read_source` read, checked on this thread.
fn plan_read(
    read: SourceRead,
    env: &dyn Fn(&str) -> Option<String>,
    kind: fn(PathBuf) -> SourceKind,
    settled: Settled,
    chosen: (Logins, Trust),
) -> Result<Plan, CoreError> {
    let (prepared, mut definition) = prepare(read, env, kind, settled, chosen)?;
    let source = prepared.source.clone();
    let checked = prepared
        .checking(env)
        .check(&mut definition, Some(&source))?;
    Ok(prepared.planned(env, definition, checked))
}

/// What a plan of a folder knows before the rules of its mounts run.
struct Prepared {
    source: PathBuf,
    name: String,
    read: Vec<String>,
    choice: Logins,
    trust: Trust,
    kind: SourceKind,
    request: Request,
    filled: Filled,
}

/// The Definition `read_source` read, resolved, and what its check needs.
fn prepare(
    (source, name, files): SourceRead,
    env: &dyn Fn(&str) -> Option<String>,
    kind: fn(PathBuf) -> SourceKind,
    settled: Settled,
    (choice, trust): (Logins, Trust),
) -> Result<(Prepared, Definition), CoreError> {
    let Settled { request, filled } = settled;
    let name = name?;
    let guard = LoginVariables::new(env, &choice);
    let files = files.map_err(|(file, e)| definition_error(&file, e))?;
    let file = files.file().to_path_buf();
    let definition = files
        .resolve(&|name| guard.read(name))
        .map_err(|e| definition_error(&file, e))?;
    let read = guard.into_read();
    let prepared = Prepared {
        kind: kind(source.clone()),
        source,
        name,
        read,
        choice,
        trust,
        request,
        filled,
    };
    Ok((prepared, definition))
}

impl Prepared {
    /// The step of the rules of a mount from the host, for this plan.
    fn checking<'a>(&'a self, env: &'a dyn Fn(&str) -> Option<String>) -> Checking<'a> {
        Checking {
            env,
            read: self.read.clone(),
            chosen: (&self.choice, &self.trust),
            git: (
                git_of(&self.request, &self.filled),
                &self.filled.git_profiles,
            ),
            allowed: self.kind.from_url().then_some(&self.request.allowed),
            data: self.filled.claude_data.as_deref(),
        }
    }

    /// The plan, once its Definition is checked.
    fn planned(
        self,
        env: &dyn Fn(&str) -> Option<String>,
        definition: Definition,
        (logins, git_given, host_access): crate::mount_rules::Checked,
    ) -> Plan {
        let Self {
            source,
            name,
            choice,
            trust,
            kind,
            request,
            filled,
            ..
        } = self;
        Plan {
            git_copy: crate::git_config::HostCopy::of(env),
            git_given,
            held: crate::home::Held::of(env).with_data(data_folder(&filled, env).as_deref()),
            name,
            source: source.display().to_string(),
            definition,
            logins,
            choice,
            trust,
            programs: Programs::default(),
            reaches_clones: None,
            host_access,
            kind,
            request,
            filled,
            display_reader: crate::display::Reader::of(env),
            host_ids: HostIds::of_this_user(),
        }
    }
}

/// The host's environment as a Definition reads it by `${localEnv:...}`, noting each variable of
/// a login it reads where the host's own is not given (SEC-logins-host-or-none-chosen §4).
struct LoginVariables<'a> {
    env: &'a dyn Fn(&str) -> Option<String>,
    choice: &'a Logins,
    read: std::sync::Mutex<Vec<String>>,
}

impl<'a> LoginVariables<'a> {
    fn new(env: &'a dyn Fn(&str) -> Option<String>, choice: &'a Logins) -> Self {
        Self {
            env,
            choice,
            read: Default::default(),
        }
    }

    /// The variables of a login that the Definition read.
    fn into_read(self) -> Vec<String> {
        self.read.into_inner().unwrap()
    }

    fn read(&self, name: &str) -> Option<String> {
        let withheld = Login::ALL
            .into_iter()
            .filter(|login| *self.choice.source(*login) != Source::Host)
            .any(|login| login.token_variables().contains(&name));
        if withheld {
            self.read.lock().unwrap().push(name.to_string());
        }
        (self.env)(name)
    }
}

/// Each way the engine offers less than the `hostRequirements` of `definition`, as a sentence. An
/// engine that does not say what it offers is not checked.
async fn host_shortfalls<B: Backend>(backend: &B, definition: &Definition) -> Vec<String> {
    let wanted = &definition.host_requirements;
    if wanted.cpus.is_none() && wanted.memory.is_none() {
        return Vec::new();
    }
    let Ok(has) = backend.capacity().await else {
        return Vec::new();
    };
    let gib = |bytes: u64| bytes as f64 / f64::from(1u32 << 30);
    let mut shortfalls = Vec::new();
    if let Some(cpus) = wanted.cpus.filter(|c| has.cpus > 0 && *c > has.cpus) {
        shortfalls.push(format!(
            "hostRequirements asks for {cpus} CPUs, and the engine offers {}",
            has.cpus
        ));
    }
    if let Some(memory) = wanted.memory.filter(|m| has.memory > 0 && *m > has.memory) {
        shortfalls.push(format!(
            "hostRequirements asks for {:.1} GiB of memory, and the engine offers {:.1} GiB",
            gib(memory),
            gib(has.memory)
        ));
    }
    shortfalls
}

/// Which logins that `choice` gives the host holds no file of, as a sentence: the Workspace starts
/// all the same, and the user signs in there or on the host (SEC-logins-host-or-none-chosen §9). It
/// tests
/// for the file alone and reads nothing of it (§10).
fn missing_logins(choice: &Logins, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    // Brood makes `gh`'s `hosts.yml` empty where it is missing, so an empty one holds no login.
    let lacks = |login: Login| {
        let file = login
            .host_folder(env)
            .map(|folder| folder.join(login.file()));
        let none = |file: PathBuf| match std::fs::metadata(file) {
            Ok(meta) => login == Login::Gh && meta.len() == 0,
            Err(_) => true,
        };
        choice.gives(login) && file.is_some_and(none)
    };
    let (claude, gh) = ("`claude`", "`gh auth login`");
    let (what, how) = match (lacks(Login::Claude), lacks(Login::Gh)) {
        (false, false) => return None,
        (true, false) => ("Claude Code", claude.to_string()),
        (false, true) => ("gh", gh.to_string()),
        (true, true) => ("Claude Code or gh", format!("{claude} and {gh}")),
    };
    Some(format!(
        "the host holds no login of {what}; sign in with {how} on the host or in the Workspace, \
         and each Workspace with the host's login has it"
    ))
}

/// The refusal of a Definition read from `file`.
fn definition_error(file: &Path, e: DefinitionError) -> CoreError {
    match e {
        // These name a property or a variable but not the file it lies in.
        DefinitionError::Invalid { .. }
        | DefinitionError::UnknownVariable(_)
        | DefinitionError::NoLocalFolder => refuse(format!("{}: {e}", file.display())),
        e => refuse(e.to_string()),
    }
}

/// What the caller asks of a start, with `start.claude` and `start.gh` where it names none; the
/// rest the settings fill in comes as `Filled`, made by `settings`
/// (API-settings-file-with-program-keys §3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    /// Run a Git URL's `initializeCommand` on the host (SEC-lifecycle-and-host-commands §4).
    pub allow_host_command: bool,
    /// Run it only where it is this one, as a refusal named it.
    pub host_command: Option<String>,
    /// The logins the call names (SEC-logins-host-or-none-chosen §2).
    pub logins: Option<Logins>,
    /// The git configuration the call names (SEC-git-config-in-a-volume §2).
    pub git: Option<crate::git_config::Git>,
    /// Let a Git URL's Definition reach the host's ports it names
    /// (SEC-host-ports-allowed-per-start §4): `--allow-host-ports` of `brood up` and
    /// `brood rebuild`, or `allowHostPorts` of the API's start.
    pub allow_host_ports: bool,
    /// Let a Git URL's Definition expose an `appPort` on the host address it names
    /// (API-daemon-exposes-app-ports §15).
    pub allow_exposure: bool,
    /// The host's paths and variables a Git URL's Definition may reach
    /// (SEC-host-access-asked-each-start §4).
    pub allowed: Allowed,
    /// Show the Workspace's windows on the host's display (SEC-host-display-only-where-asked §1).
    pub display: bool,
    /// Bring Claude Code in where the Workspace lacks it, or up to the host's copy where it is
    /// older (OPS-programs-current-from-host-copies §2).
    pub with_claude: bool,
    /// Install `gh` where the Workspace lacks it (OPS-programs-current-from-host-copies §2).
    pub with_gh: bool,
}

/// A start's request with what the settings filled in beside it. A request alone has the
/// built-in values of the settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    pub request: Request,
    pub filled: Filled,
}

impl From<Request> for Settled {
    fn from(request: Request) -> Self {
        Self {
            request,
            filled: Filled::default(),
        }
    }
}

impl Settled {
    /// The logins a new Workspace gets: those the call names, else none for a Git URL that no
    /// trusted source matches, whatever the settings say (SEC-logins-host-or-none-chosen §2).
    pub fn logins_of_url(&self) -> Logins {
        self.request.logins.clone().unwrap_or(Logins::NONE)
    }

    /// The logins a new Workspace of the local folder `folder` gets: those the call names, else
    /// those of the settings, `gh`'s by its GitHub remote where `logins.gh` is `auto`
    /// (SEC-logins-host-or-none-chosen §7, §18).
    pub fn logins_of_folder(&self, folder: &Path) -> (Logins, Trust) {
        if let Some(named) = &self.request.logins {
            return (named.clone(), Trust::Unasked);
        }
        Self::by_remote(self.filled.default_logins.of_folder(Some(folder)))
    }

    /// `logins_of_folder`, with the folder's repository read within `budget`.
    async fn logins_of_folder_within(
        &self,
        budget: &Budget,
        folder: &Path,
    ) -> Result<(Logins, Trust), CoreError> {
        if let Some(named) = &self.request.logins {
            return Ok((named.clone(), Trust::Unasked));
        }
        let defaults = self.filled.default_logins;
        let of_folder = move |folder: &Path| Ok(defaults.of_folder(Some(folder)));
        Ok(Self::by_remote(budget.read(folder, of_folder).await?))
    }

    fn by_remote((logins, why): (Logins, Option<String>)) -> (Logins, Trust) {
        match why {
            Some(why) => (logins, Trust::ByRemote(why)),
            None => (logins, Trust::Unasked),
        }
    }
}

/// How a rebuild replaces the container of a Workspace, where a start makes none
/// (API-workspace-rebuilt-from-its-definition).
#[derive(Default)]
pub(crate) struct Replacing<'a> {
    /// The Workspace's container, which goes once the engine took one like the new one (§4).
    pub old: Option<&'a Workspace>,
    /// The images set aside while a build without the cache makes them anew (§8).
    pub aside: Option<Aside>,
    /// The old container had the host's display (§5).
    pub had_display: bool,
}

/// Starts `source`, a local folder or a Git URL, as a Workspace, as `brood up` and the API's
/// start do: plans it for `request`, cloning a URL into the volume or into `into`, and brings it
/// up, reporting each phase to `progress`. It calls `connect` for the engine only after the
/// checks that need none, so that a refused local folder reaches no engine. Only where the folder
/// may be a Git URL's clone, by Brood's record or by a link to its Definition, does it list the
/// containers first (API-definition-subset-grown-by-adrs §9, SEC-logins-host-or-none-chosen §3,
/// SEC-engine-socket-kept-out §3).
pub(crate) async fn start<'b, B: Backend + 'b>(
    connect: impl FnOnce() -> Result<&'b B, CoreError>,
    source: &str,
    into: Option<&Path>,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    request: impl Into<Settled>,
    progress: Progress<'_>,
) -> Result<Up, CoreError> {
    let settled: Settled = request.into();
    let (backend, plan) =
        plan_source(connect, source, into, host_user, env, settled, progress).await?;
    let up = up_with(backend, with_programs(plan, env), progress).await?;
    say_missing_logins(&up, env, progress);
    Ok(up)
}

/// `plan` with the host's copies of the programs its request asks to bring.
pub(crate) fn with_programs(mut plan: Plan, env: &(dyn Fn(&str) -> Option<String> + Sync)) -> Plan {
    let copies = |brings: bool, p| brings.then(|| Copies::of_host(p, env).ok()).flatten();
    plan.programs = Programs {
        claude: copies(plan.request.with_claude, Program::Claude),
        gh: copies(plan.request.with_gh, Program::Gh),
    };
    plan
}

/// Names to `progress` each login the container of `up` has and the host lacks
/// (SEC-logins-host-or-none-chosen §9).
pub(crate) fn say_missing_logins(
    up: &Up,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    progress: Progress<'_>,
) {
    if let Some(missing) = up.logins.as_ref().and_then(|has| missing_logins(has, env)) {
        progress(Phase::LoginsMissing(missing));
    }
}

/// The plan of `start`, which carries `settled` whole for every source, and the engine `connect`
/// gave.
async fn plan_source<'b, B: Backend + 'b>(
    connect: impl FnOnce() -> Result<&'b B, CoreError>,
    source: &str,
    into: Option<&Path>,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    settled: Settled,
    progress: Progress<'_>,
) -> Result<(&'b B, Plan), CoreError> {
    if git::is_url(source) {
        let backend = connect()?;
        // Nothing is cloned for a URL that has its clone in the volume already.
        let into = match into {
            Some(_) if settled.filled.into_is_default => {
                // One that runs from a host folder has that folder as its source.
                let name = git::repo_name(source)?;
                let elsewhere = list(backend).await?;
                let elsewhere = elsewhere
                    .iter()
                    .any(|w| w.name == name && w.source != source);
                let keeps = !elsewhere && git::volume_holds(backend, source).await?;
                into.filter(|_| !keeps)
            }
            into => into,
        };
        let plan = plan_url_with(backend, source, into, host_user, env, settled, progress).await?;
        Ok((backend, plan))
    } else if into.is_some() {
        Err(refuse(format!(
            "--into clones a Git URL, and {source} is none"
        )))
    } else {
        let budget = Budget::default();
        plan_by_folder(connect, &budget, Path::new(source), env, settled).await
    }
}

/// The plan of the clone of a Git URL in the host folder `folder`, with the logins of `chosen`,
/// read within `budget`.
pub(crate) async fn plan_clone<B: Backend>(
    backend: &B,
    budget: &Budget,
    folder: &Path,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    settled: Settled,
    chosen: (Logins, Trust),
) -> Result<Plan, CoreError> {
    budget.read(folder, refuse_links_to_definition).await?;
    let mut plan =
        plan_folder_within(budget, folder, env, SourceKind::HostClone, settled, chosen).await?;
    let own = Own::Folder(Path::new(&plan.source));
    plan.reaches_clones = reaches_clones(
        backend,
        (budget, folder),
        &plan.definition,
        &plan.logins.mounts,
        own,
        &plan.filled,
        env,
    )
    .await?;
    Ok(plan)
}

/// The plan for the folder `source`: a local folder's, or that of a Git URL's clone where the
/// container the folder has already says so, since whoever works in that container can change the
/// Definition (SEC-host-access-asked-each-start §10). Each read of the folder is made within
/// `budget`.
pub(crate) async fn plan_by_folder<'b, B: Backend + 'b>(
    connect: impl FnOnce() -> Result<&'b B, CoreError>,
    budget: &Budget,
    source: &Path,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    settled: Settled,
) -> Result<(&'b B, Plan), CoreError> {
    // A folder that does not answer, such as one on a network mount that hangs, fails the start
    // before anything reads it; one a start refuses is refused below.
    budget
        .read(source, |source| {
            let _ = std::fs::metadata(source);
            Ok(())
        })
        .await?;
    let local = async |settled: Settled| {
        let chosen = settled.logins_of_folder_within(budget, source).await?;
        plan_folder_within(budget, source, env, SourceKind::Folder, settled, chosen).await
    };
    // The Definition of a clone is read by the rules of one alone. So the engine is asked first
    // where Brood recorded the folder, or where a link leads to the Definition. Any other folder is
    // refused before that.
    let (folder, links) = budget
        .read(source, |source| {
            let folder = crate::paths::existing(source).ok();
            let links = folder
                .as_deref()
                .is_some_and(|folder| refuse_links_to_definition(folder).is_err());
            Ok((folder, links))
        })
        .await?;
    let asks_first =
        folder.is_some_and(|folder| clones::lies_in(env, &folder).unwrap_or(true) || links);
    if asks_first {
        let backend = connect()?;
        let plan = match container_of_clone(backend, budget, source, env).await? {
            Some(container) => plan_again(backend, budget, source, env, settled, container).await?,
            None => local(settled).await?,
        };
        return Ok((backend, plan));
    }
    let plan = local(settled).await?;
    let backend = connect()?;
    let plan = match container_of_clone(backend, budget, source, env).await? {
        Some(container) => {
            let settled = Settled {
                request: plan.request,
                filled: plan.filled,
            };
            plan_again(backend, budget, source, env, settled, container).await?
        }
        None => plan,
    };
    Ok((backend, plan))
}

/// The container that the folder `source` has as the clone of a Git URL: by its label, or by
/// Brood's record for one of a brood before the label.
async fn container_of_clone<B: Backend>(
    backend: &B,
    budget: &Budget,
    source: &Path,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<Option<crate::ContainerSummary>, CoreError> {
    let canonical = |source: &Path| Ok(crate::paths::existing(source).ok());
    let Some(folder) = budget.read(source, canonical).await? else {
        return Ok(None);
    };
    let (name, text) = (name_of_folder(&folder)?, folder.display().to_string());
    let existing = backend.list(NAME_LABEL).await?.into_iter().find(|c| {
        c.labels.get(NAME_LABEL) == Some(&name) && c.labels.get(SOURCE_LABEL) == Some(&text)
    });
    let Some(existing) = existing else {
        return Ok(None);
    };
    let origin = clones::origin_of_container(&existing.labels, &folder, env, clones::Asker::Start)?;
    Ok(origin.from_url.then_some(existing))
}

/// The plan for the clone `source` that has `container` already, which keeps the logins it has.
async fn plan_again<B: Backend>(
    backend: &B,
    budget: &Budget,
    source: &Path,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    mut settled: Settled,
    container: crate::ContainerSummary,
) -> Result<Plan, CoreError> {
    let folder = budget
        .read(source, |source| {
            crate::paths::existing(source)
                .map_err(|e| refuse(format!("cannot open {}: {e}", source.display())))
        })
        .await?;
    // The advice is for a clone whose `.git/config` Brood refuses, not for one that does not
    // answer.
    let local = host_access::made_local(&folder);
    let advised = move |e: CoreError| refuse(format!("{e}. {local}"));
    let config = {
        let advised = advised.clone();
        budget
            .read(&folder, move |folder| {
                git::host_config(folder).map_err(advised)
            })
            .await?
    };
    git::check_host_config(&folder, &config, env).map_err(advised)?;
    let name = container.labels.get(NAME_LABEL).unwrap_or(&container.id);
    let kept = crate::labels::Kept::read(&container.labels, name, Default::default())?;
    settled.request.logins = settled.request.logins.or(kept.logins);
    let chosen = (settled.logins_of_url(), Trust::Unasked);
    plan_clone(backend, budget, &folder, env, settled, chosen).await
}

/// How the user gets a new container for `plan`. A clone on the host stays a Git URL's by a
/// rebuild alone: without a container its folder is a local one.
pub(crate) fn anew(plan: &Plan, options: &str) -> String {
    if plan.kind.on_host() {
        format!("`brood rebuild {}{options}` creates it anew", plan.name)
    } else {
        format!(
            "`brood rm {}` and `brood up{options}` create it anew",
            plan.name
        )
    }
}

/// Refuses a symbolic link on the way to the Definition or its lockfile in `folder`, a clone of a
/// Git URL on the host, before either is read (SEC-url-sources-read-within-clone §3).
fn refuse_links_to_definition(folder: &Path) -> Result<(), CoreError> {
    if let Ok(file) = brood_devcontainer::find(folder) {
        git::refuse_host_links(folder, &file)?;
        git::refuse_host_links(folder, &brood_devcontainer::lock_path(&file))?;
    }
    Ok(())
}

/// Clones the Git URL `url` into the volume `dc-projects`, or into the host folder `into`, or
/// finds the clone made before, and checks it as `plan` checks a folder (G-6,
/// ARC-git-urls-cloned-by-helper). `host_user` (`uid:gid`) owns a clone on the host. The host's
/// logins are withheld (SEC-logins-host-or-none-chosen §2).
pub async fn plan_url<B: Backend>(
    backend: &B,
    url: &str,
    into: Option<&Path>,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<Plan, CoreError> {
    plan_url_with(
        backend,
        url,
        into,
        host_user,
        env,
        Request::default(),
        &|_| {},
    )
    .await
}

/// `plan_url` for `request`, with the logins it names
/// (SEC-logins-host-or-none-chosen §2), and reporting each phase to `progress`.
pub async fn plan_url_with<B: Backend>(
    backend: &B,
    url: &str,
    into: Option<&Path>,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    request: impl Into<Settled>,
    progress: Progress<'_>,
) -> Result<Plan, CoreError> {
    let settled: Settled = request.into();
    let name = git::repo_name(url)?;
    if let Some(dir) = into {
        progress(Phase::Cloning(url.to_string()));
        // The reads of the host folder share one budget, the clone's and the plan's.
        let budget = Budget::default();
        let target = Target::Host(dir.to_path_buf());
        let cloned = git::clone_within(backend, &budget, url, &target, host_user, env).await?;
        let folder = cloned.folder.expect("a clone on the host has a folder");
        let chosen = logins_of_url(&settled, url, cloned.origin);
        return plan_clone(backend, &budget, &folder, env, settled, chosen).await;
    }
    // A name another source holds is refused before anything is cloned or reused.
    if let Some(other) = list(backend).await?.into_iter().find(|w| w.name == name)
        && other.source != url
    {
        return Err(taken(&name, &other));
    }
    progress(Phase::Cloning(url.to_string()));
    let cloned = git::clone(backend, url, &Target::Volume, host_user, env).await?;
    let (choice, trust) = logins_of_url(&settled, url, cloned.origin);
    progress(Phase::ReadingDefinition);
    let (file, text) = git::read_definition(backend, &name).await?;
    let origin = Origin::Volume {
        volume: git::VOLUME,
        name: &name,
    };
    // Read before any await: the guard holds the host's environment, which crosses no thread.
    let (mut definition, read) = {
        let guard = LoginVariables::new(env, &choice);
        let definition =
            brood_devcontainer::resolve_from(origin, &file, &text, &|name| guard.read(name))
                .map_err(|e| definition_error(&file, e))?;
        (definition, guard.into_read())
    };
    if !definition.features.is_empty() {
        // The lockfile beside the Definition, as a path in the clone.
        let lock = brood_devcontainer::lock_path(&file);
        let prefix = format!("{}/{name}/", git::VOLUME);
        let relative = lock.to_string_lossy();
        let relative = relative.strip_prefix(&prefix).unwrap_or(&relative);
        if let Some(text) = git::read_file(backend, &name, relative).await? {
            brood_devcontainer::apply_lock(&mut definition, &lock, &text)
                .map_err(|e| definition_error(&lock, e))?;
        }
    }
    let Settled { request, filled } = settled;
    // A temporary: the check holds the host's environment, which crosses no await, so its owned
    // form runs within one budget of its own, named by the Definition's file.
    let owned = Checking {
        env,
        read,
        chosen: (&choice, &trust),
        git: (git_of(&request, &filled), &filled.git_profiles),
        allowed: Some(&request.allowed),
        data: filled.claude_data.as_deref(),
    }
    .owned();
    let budget = Budget::default();
    let file = definition.file.clone();
    let (definition, (logins, git_given, host_access)) =
        owned.check_within(&budget, &file, definition, None).await?;
    let own = Own::Volume(&name);
    let reaches_clones = reaches_clones(
        backend,
        (&budget, &file),
        &definition,
        &logins.mounts,
        own,
        &filled,
        env,
    )
    .await?;
    Ok(Plan {
        git_copy: crate::git_config::HostCopy::of(env),
        git_given,
        held: crate::home::Held::of(env).with_data(data_folder(&filled, env).as_deref()),
        name,
        source: url.to_string(),
        definition,
        logins,
        choice,
        trust,
        programs: Programs::default(),
        reaches_clones,
        host_access,
        kind: SourceKind::VolumeClone {
            home: crate::xdg::home(env),
        },
        request,
        filled,
        display_reader: crate::display::Reader::of(env),
        host_ids: None,
    })
}

/// The refusal of a name the Workspace `other`, from another source, holds.
pub(crate) fn taken(name: &str, other: &Workspace) -> CoreError {
    refuse(format!(
        "a Workspace named '{name}' already exists, from {}; rename the source, or remove that \
         Workspace's container {}",
        if other.source.is_empty() {
            "an unknown source"
        } else {
            &other.source
        },
        short(&other.container)
    ))
}

/// Refuses an environment name the engine cannot carry, or one the Brood Server would misread in
/// `BROOD_UNSET`, before any call to the engine.
pub(crate) fn check_env_names(d: &Definition) -> Result<(), CoreError> {
    let names = d
        .container_env
        .keys()
        .map(|k| ("containerEnv", k))
        .chain(d.remote_env.keys().map(|k| ("remoteEnv", k)));
    for (property, name) in names {
        let reserved = property == "remoteEnv" && (name.contains(',') || name == "BROOD_UNSET");
        if name.is_empty() || name.contains(['=', '\0']) || reserved {
            return Err(refuse(format!(
                "{}: {property}: '{name}' is no variable name brood can set",
                d.file.display()
            )));
        }
    }
    Ok(())
}

/// `ports` sorted, each once, so that their order and a repeat make no difference.
fn port_set(mut ports: Vec<u16>) -> Vec<u16> {
    ports.sort_unstable();
    ports.dedup();
    ports
}

/// The ports of the host's loopback in `ports`, or that there are none, for a note.
fn port_list(ports: &[u16]) -> String {
    if ports.is_empty() {
        "no port".into()
    } else {
        let ports: Vec<String> = ports.iter().map(u16::to_string).collect();
        format!("port {}", ports.join(", "))
    }
}

/// The ports of the host's loopback the Workspace of `plan` reaches: its Definition's
/// `hostPorts`, for a Git URL's only where the user allowed them
/// (SEC-host-ports-allowed-per-start §4).
pub fn host_ports(plan: &Plan) -> Vec<u16> {
    if plan.kind.from_url() && !plan.request.allow_host_ports {
        Vec::new()
    } else {
        plan.definition.brood.host_ports.clone()
    }
}

/// Each `appPort` of the Workspace of `plan` exposed on the host address it names, with its host
/// port: for a Git URL's Definition only where the user allowed it
/// (API-daemon-exposes-app-ports §15).
pub fn exposed(plan: &Plan) -> Vec<std::net::SocketAddr> {
    if plan.kind.from_url() && !plan.request.allow_exposure {
        return Vec::new();
    }
    named_exposures(&plan.definition)
}

/// Each `appPort` of `definition` that names a host address, with its host port.
fn named_exposures(definition: &Definition) -> Vec<std::net::SocketAddr> {
    let ports = definition.app_ports.iter();
    ports
        .filter_map(|p| Some(std::net::SocketAddr::new(p.address?, p.host)))
        .collect()
}

/// The container a planned Workspace is created from: its Definition's image, mounts, user, and
/// environment, with the labels that record it.
pub fn spec(plan: &Plan) -> ContainerSpec {
    let d = &plan.definition;
    let mut metadata = serde_json::Map::new();
    if let Some(user) = d.remote_user.as_ref().or(d.container_user.as_ref()) {
        metadata.insert("remoteUser".into(), user.clone().into());
    }
    if !d.forward_ports.is_empty() {
        metadata.insert("forwardPorts".into(), d.forward_ports.clone().into());
    }
    // How each port is forwarded, as the Definition gives it (API-daemon-exposes-app-ports §2).
    d.ports_attributes.insert_into(&mut metadata);
    if !d.remote_env.is_empty() {
        let env = d
            .remote_env
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    v.clone().map_or(serde_json::Value::Null, Into::into),
                )
            })
            .collect();
        metadata.insert("remoteEnv".into(), serde_json::Value::Object(env));
    }
    // The collector's port is held where the container reaches the collector by Brood's address,
    // and is not on the host's network already (OPS-one-collector-shown-per-signal §9).
    let collector_port = plan
        .filled
        .collector_port
        .filter(|_| !d.run_args.host_network && !d.container_env.contains_key(COLLECTOR_VARIABLE));
    let written = crate::labels::Written {
        name: &plan.name,
        source: &plan.source,
        logins: &plan.choice,
        git: &plan.git(),
        from_url: plan.kind.from_url(),
        claude_data: (plan.logins.claude_data.as_ref())
            .map(|data| data.of(&plan.name).display().to_string()),
        host_ports: &host_ports(plan),
        app_ports: &d.app_ports,
        exposed: &exposed(plan),
        collector_port,
    };
    let mut labels = written.labels();
    labels.insert(
        METADATA_LABEL.to_string(),
        serde_json::Value::Array(vec![metadata.into()]).to_string(),
    );
    let mut mounts = vec![d.workspace_mount.clone()];
    mounts.extend(d.mounts.iter().cloned());
    mounts.extend(plan.logins.mounts.iter().cloned());
    // The volume of git's configuration, Brood's own mount (SEC-git-config-in-a-volume §9).
    if plan.git() != crate::git_config::Git::None {
        mounts.push(crate::git_config::mount_of(&plan.name));
    }
    // What the Definition sets itself wins (OPS-one-collector-shown-per-signal §8).
    let telemetry = plan.filled.telemetry.iter();
    let telemetry = telemetry.filter(|(name, _)| !d.container_env.contains_key(*name));
    ContainerSpec {
        image: d.image.clone(),
        labels,
        env: d
            .container_env
            .iter()
            .chain(telemetry)
            .chain(plan.logins.env.iter().map(|(k, v)| (k, v)))
            .chain(plan.git_given.env.iter().map(|(k, v)| (k, v)))
            .map(|(k, v)| format!("{k}={v}"))
            .collect(),
        user: d.container_user.clone(),
        working_dir: d.workspace_folder.clone(),
        entrypoint: vec![
            "/bin/sh".into(),
            "-c".into(),
            KEEP_RUNNING.into(),
            "-".into(),
        ],
        mounts,
        userns: None,
        run_args: d.run_args.clone(),
        devices: Vec::new(),
        group_add: Vec::new(),
        security_opt: Vec::new(),
    }
}

/// A Workspace `brood up` brought up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Up {
    pub name: String,
    pub source: String,
    pub container: String,
    /// The folder in the container that tools open.
    pub folder: String,
    /// The user the Brood Server runs as; the image's where `None`.
    pub user: Option<String>,
    pub outcome: Outcome,
    /// The logins its container was created with, whatever this start asked for; `None` for one
    /// that names none, of a `brood` before the label.
    pub logins: Option<Logins>,
    /// The create commands to run in the container, by property, then to mark as done with
    /// `mark_created` (SEC-lifecycle-and-host-commands §3).
    pub create_commands: Vec<(String, Command)>,
    /// The start command to run in the container after them.
    pub start_commands: Vec<(String, Command)>,
}

/// Brings a planned Workspace up. It refuses a name another source already holds; a Workspace
/// brought up again from its own source is the same one, started where it stopped.
pub async fn up<B: Backend>(backend: &B, plan: Plan) -> Result<Up, CoreError> {
    up_with(backend, plan, &|_| {}).await
}

/// `up`, reporting each phase to `progress`.
pub async fn up_with<B: Backend>(
    backend: &B,
    plan: Plan,
    progress: Progress<'_>,
) -> Result<Up, CoreError> {
    let existing = named(backend, &plan.name).await?;
    // Every refusal comes before the engine pulls, installs, or creates anything (§4).
    let decision = decide(&plan, existing.as_ref())?;
    let (plan, claude_phases) = final_plan(backend, plan, &decision, progress).await?;
    let replacing = Replacing::default();
    bring_up(backend, &plan, decision, claude_phases, replacing, progress).await
}

/// The Workspace that has the name `name`, of whatever source.
pub(crate) async fn named<B: Backend>(
    backend: &B,
    name: &str,
) -> Result<Option<Workspace>, CoreError> {
    Ok(list(backend).await?.into_iter().find(|w| w.name == name))
}

/// Makes `plan` final for `decision` before `bring_up` brings it up, so that `bring_up` changes
/// nothing of it. It names what the Definition asks that a start does not act on, first, as a
/// start always did. For a new container it withholds Claude Code's login from root under a
/// rootful engine and lays out Claude Code's data, before any other call to the engine
/// (OPS-claude-data-kept-per-workspace §2 to §7, §13). It returns the phases of Claude Code's data,
/// which `bring_up` reports after those of the logins.
pub(crate) async fn final_plan<B: Backend>(
    backend: &B,
    mut plan: Plan,
    decision: &Decision,
    progress: Progress<'_>,
) -> Result<(Plan, Vec<Phase>), CoreError> {
    for property in &plan.definition.not_acted_on {
        progress(Phase::NotApplied(format!(
            "{property} of the definition, which brood does not act on"
        )));
    }
    if plan.definition.run_args.host_network {
        progress(Phase::HostNetwork);
    }
    if matches!(decision.step, Step::Create) && plan.kind.from_url() && !plan.request.allow_exposure
    {
        let named = named_exposures(&plan.definition);
        if !named.is_empty() {
            progress(Phase::NotApplied(format!(
                "the addresses of appPort {} of a Git URL's definition, which a Workspace \
                 exposes only with --allow-exposure; its ports are served on 127.0.0.1",
                exposed_text(&named)
            )));
        }
    }
    // Claude Code's data of a new container, laid out before any other call to the engine; its
    // phases follow those of the logins.
    let mut claude_phases = Vec::new();
    // Root in a container of a rootful engine writes the shared base as the host's root, so such
    // a container gets no login of Claude Code (§4).
    if matches!(decision.step, Step::Create)
        && plan.choice.claude == Source::Host
        && is_root_user(&plan.definition)
        && !backend.rootless().await?
        && plan.logins.withhold_claude()
    {
        plan.choice.claude = Source::None;
        claude_phases.push(Phase::ClaudeLoginWithheld(format!(
            "the Workspace gets no login of Claude Code: its remote user is root, and under this \
             rootful engine root would write the host's Claude Code folder as the host's root; \
             name a remoteUser other than root in the definition, then `brood rebuild {} --logins \
             host` gives it the login",
            plan.name
        )));
    }
    if matches!(decision.step, Step::Create)
        && let Some(data) = plan.logins.claude_data.clone()
    {
        if let Some(kept) = data.take_up(&plan.name, &plan.source)? {
            claude_phases.push(Phase::ClaudeDataKept(kept));
        }
        // Without the login, the volume of §8 is checked as the folder is (§3).
        if data.host.is_none() {
            let volumes = backend.volumes().await?;
            let kept = crate::claude_data::take_up_volume(&volumes, &plan.name, &plan.source)?;
            claude_phases.extend(kept.map(Phase::ClaudeDataKept));
        }
        let layout = data.lay_out(&plan.name, &plan.source)?;
        claude_phases.push(Phase::ClaudeData(layout.said()));
        claude_phases.extend(layout.shared().map(Phase::ClaudeDataShared));
        plan.logins.mounts.extend(layout.mounts);
        plan.logins.env.extend(layout.env);
        plan.logins.read_only = layout.read_only;
        plan.logins.claude_volume = layout.volume;
    }
    Ok((plan, claude_phases))
}

/// What an existing container keeps of what a start would give a new one, once `reconcile` found
/// that nothing of it refuses the start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reconciled {
    /// The logins it has; `None` where a brood before the label made it.
    pub logins: Option<Logins>,
    /// The git configuration it has, which a start writes anew
    /// (SEC-git-config-in-a-volume §6, §12).
    pub git: Option<crate::git_config::Git>,
    /// Whether it is one from before the volume, which binds a copy under `brood/git` that a start
    /// writes on the host (SEC-git-config-in-a-volume §17).
    pub git_bound: bool,
    /// What the binds of Claude Code's data of a stopped container need, made only once nothing
    /// refuses its start (OPS-claude-data-kept-per-workspace §5, §6).
    pub remade: Option<Remade>,
    /// Whether it has the host's display, which it keeps (SEC-host-display-only-where-asked §5).
    pub display: bool,
}

/// What the binds of Claude Code's data of a stopped container need at its start: the host's
/// folder, its own folder, and the entries of the host's folder it binds at the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Remade {
    pub host: PathBuf,
    pub own: PathBuf,
    pub at_top: Vec<PathBuf>,
}

/// Reconciles the existing `container` of the plan, which `step` starts or finds running, with
/// the plan: it refuses what the container keeps and this start does not allow, names each choice
/// this start asks otherwise, and returns what the container keeps. A container keeps what it was
/// created with, and the daemon holds the ports of its label
/// (SEC-host-ports-allowed-per-start §4).
/// A start refuses a port the label holds and the Definition or the request of this start does not
/// allow, and names a port it allows that the container lacks.
pub(crate) async fn reconcile<B: Backend>(
    backend: &B,
    plan: &Plan,
    step: &Step,
    container: &str,
    progress: Progress<'_>,
) -> Result<Reconciled, CoreError> {
    let info = backend.inspect(container).await?;
    // What the container keeps, read from its labels in one place; each choice this start
    // asks otherwise is named below.
    let kept = crate::labels::Kept::read(&info.labels, &plan.name, Default::default())?;
    // A mount the home's rule refuses keeps the container from any start, before anything
    // runs in it (SEC-home-via-workspace-and-logins §5).
    let folder = crate::host_path(&plan.definition.workspace_mount).map(Path::to_path_buf);
    let claude_data = kept.claude_data.clone();
    crate::mount_rules::existing(
        &plan.held,
        &plan.name,
        &plan.definition.file,
        &info.binds,
        folder.as_deref(),
        claude_data.as_deref(),
    )?;
    let has = kept.logins.clone();
    // An entry speaks up only where the container has no login: one with another was asked for.
    let bare = has.as_ref().is_none_or(|has| *has == Logins::NONE);
    let given = (bare && matches!(plan.trust, Trust::Given(..))).then_some(&plan.choice);
    if let Some(asked) = plan.request.logins.as_ref().or(given)
        && has.as_ref() != Some(asked)
    {
        // A brood before the label made the container, with the host's logins or without any.
        let has = has
            .as_ref()
            .map_or("keeps those it was made with".into(), |h| {
                format!("has '{h}'")
            });
        progress(Phase::NotApplied(format!(
            "the logins '{asked}', which a container gets only when it is created: it {has}; {}",
            anew(plan, &format!(" --logins {asked}"))
        )));
    }
    let has_git = kept.git.clone();
    if let Some(asked) = &plan.request.git
        && has_git.as_ref() != Some(asked)
    {
        let has = has_git
            .as_ref()
            .map_or("has none of brood's".into(), |h| format!("has '{h}'"));
        progress(Phase::NotApplied(format!(
            "the git configuration '{asked}', which a container gets only when it is created: \
             it {has}; {}",
            anew(plan, &format!(" --git {asked}"))
        )));
    }
    let git_bound = plan.held.binds_git(&info.binds);
    // A container keeps its folder of Claude Code's data, which a change of the setting
    // claude.dataFolder reaches only at its creation (OPS-claude-data-kept-per-workspace §1).
    // So each start names it once the setting gives another folder, even one that asks for
    // nothing, until the container is made anew. One from before that layout has none, and is
    // refused or let pass by §12 there.
    if let Some(asked) = plan.logins.claude_data.as_ref().map(|d| d.of(&plan.name))
        && let Some(has) = claude_data.as_ref().filter(|has| **has != asked)
    {
        progress(Phase::NotApplied(format!(
            "the folder {} of Claude Code's data, which a container gets only when it is \
             created: it has {}; {}",
            asked.display(),
            has.display(),
            anew(plan, "")
        )));
    }
    let display = kept.display;
    // The engine binds no missing source: what the binds of Claude Code's data need is made
    // again at the start (OPS-claude-data-kept-per-workspace §5, §6).
    let mut remade = None;
    if let (Step::Start(_), Some(own)) = (step, &claude_data) {
        // A container with the login binds the places of its own folder (§5); one without it,
        // its volume and nothing of the host (§8).
        let with_login = info
            .binds
            .iter()
            .any(|(s, _)| Path::new(s).parent() == Some(own.as_path()));
        let host = plan.held.claude().filter(|_| with_login);
        if let Some(host) = host {
            let at_top: Vec<PathBuf> = info
                .binds
                .iter()
                .map(|(source, _)| PathBuf::from(source))
                .filter(|source| {
                    source.parent().map(crate::paths::as_the_kernel).as_deref() == Some(host)
                })
                .collect();
            remade = Some(Remade {
                host: host.to_path_buf(),
                own: own.clone(),
                at_top,
            });
        }
    }
    let held = port_set(kept.host_ports);
    let allowed = port_set(host_ports(plan));
    let unallowed: Vec<u16> = held
        .iter()
        .copied()
        .filter(|p| !allowed.contains(p))
        .collect();
    if !unallowed.is_empty() {
        let allow = if plan.kind.from_url() && !plan.request.allow_host_ports {
            ", or `brood up --allow-host-ports` allows them"
        } else {
            ""
        };
        let local = match plan.kind.on_host() {
            true => format!(". {}", host_access::made_local(Path::new(&plan.source))),
            false => String::new(),
        };
        let message = format!(
            "Workspace '{}' reaches {} of the host, which this start does not allow; \
             {}{allow}{local}",
            plan.name,
            port_list(&unallowed),
            anew(
                plan,
                if plan.kind.from_url()
                    && !plan.request.allow_host_ports
                    && !plan.definition.brood.host_ports.is_empty()
                {
                    " --allow-host-ports"
                } else {
                    ""
                }
            )
        );
        // The refusal says what a permission lifts only where the Definition still names
        // each port, so that allowing them starts it (SEC-host-ports-allowed-per-start §4).
        let named = &plan.definition.brood.host_ports;
        return Err(
            if plan.kind.from_url()
                && !plan.request.allow_host_ports
                && unallowed.iter().all(|p| named.contains(p))
            {
                CoreError::HostPorts {
                    ports: unallowed,
                    message,
                }
            } else {
                refuse(message)
            },
        );
    }
    if held != allowed {
        progress(Phase::NotApplied(format!(
            "customizations.brood.hostPorts, which a container gets only when it is created: \
             it reaches {} of the host, and this start allows {}; {}",
            port_list(&held),
            port_list(&allowed),
            anew(
                plan,
                if plan.kind.from_url() {
                    " --allow-host-ports"
                } else {
                    ""
                }
            )
        )));
    }
    // A container keeps the addresses it exposes on; a Git URL's exposes only by this start's
    // permission (API-daemon-exposes-app-ports §15).
    let held = kept.exposed;
    let allowed = exposed(plan);
    if plan.kind.from_url() && !plan.request.allow_exposure && !held.is_empty() {
        let local = match plan.kind.in_volume() {
            false => format!(". {}", host_access::made_local(Path::new(&plan.source))),
            true => String::new(),
        };
        return Err(CoreError::Exposure {
            message: format!(
                "Workspace '{}' exposes its ports on {} of the host, which this start does \
                 not allow: `brood up --allow-exposure` allows it, or `brood rm {}` and \
                 `brood up` create it anew{local}",
                plan.name,
                exposed_text(&held),
                plan.name
            ),
            addresses: held,
        });
    }
    if held != allowed {
        let shown = |at: &[std::net::SocketAddr]| match at {
            [] => "none".to_string(),
            at => exposed_text(at),
        };
        progress(Phase::NotApplied(format!(
            "the addresses of appPort, which a container gets only when it is created: it \
             exposes {}, and this start {}; {}",
            shown(&held),
            shown(&allowed),
            anew(plan, "")
        )));
    }
    Ok(Reconciled {
        logins: has,
        git: has_git,
        git_bound,
        remade,
        display,
    })
}

/// Brings the Workspace of the final `plan` up as `decision` says, after its refusals and
/// `final_plan`: it starts the container that runs or stopped, once `reconcile` passed it, or
/// creates one, which replaces the container of `replacing` where a rebuild names one.
/// `claude_phases`, those `final_plan` made, follow the phases of the logins.
pub(crate) async fn bring_up<B: Backend>(
    backend: &B,
    plan: &Plan,
    decision: Decision,
    claude_phases: Vec<Phase>,
    replacing: Replacing<'_>,
    progress: Progress<'_>,
) -> Result<Up, CoreError> {
    let kept = match &decision.step {
        Step::Start(container) | Step::Running(container) => {
            Some(reconcile(backend, plan, &decision.step, container, progress).await?)
        }
        Step::Create => None,
    };
    let logins = match &kept {
        Some(kept) => kept.logins.clone(),
        None => Some(plan.choice.clone()),
    };
    // A volume of the name of git's that is none of Brood's is refused before the engine pulls,
    // builds, or creates anything (SEC-git-config-in-a-volume §5).
    if matches!(decision.step, Step::Create) && plan.git() != crate::git_config::Git::None {
        let volumes = backend.volumes().await?;
        Kind::Git.take_up(&volumes, &plan.name, &plan.source)?;
    }
    // The host's display, read before anything is pulled or created where a new container asks
    // for it (SEC-host-display-only-where-asked).
    let had_display = replacing.had_display;
    let has_display = kept.as_ref().map(|kept| kept.display);
    let display = crate::display::start(plan, &decision.step, had_display, has_display, progress)?;
    if plan.kind.from_url()
        && !plan.request.allow_host_ports
        && !plan.definition.brood.host_ports.is_empty()
    {
        progress(Phase::NotApplied(
            "customizations.brood.hostPorts of a Git URL's definition, which a Workspace reaches \
             only with --allow-host-ports"
                .into(),
        ));
    }
    if !matches!(decision.step, Step::Running(_)) {
        for shortfall in host_shortfalls(backend, &plan.definition).await {
            progress(Phase::HostRequirements(shortfall));
        }
    }
    if matches!(decision.step, Step::Create) {
        let why = match &plan.trust {
            Trust::Withheld(why) => Some(why.clone()),
            _ => None,
        };
        if plan.logins.withheld || why.is_some() {
            progress(Phase::LoginsWithheld(why));
        }
        match &plan.trust {
            Trust::Given(by) => progress(Phase::LoginsTrusted(by.clone())),
            Trust::ByRemote(why) => progress(Phase::LoginsByRemote(why.clone())),
            _ => {}
        }
        for replaced in &plan.logins.replaced {
            progress(Phase::LoginsReplaced(replaced.clone()));
        }
    }
    // What was said of Claude Code's data of a new container, after the logins.
    for phase in claude_phases {
        progress(phase);
    }
    let (container, outcome) = match (decision.step, kept) {
        (Step::Running(container), _) => (container, Outcome::Running),
        // `reconcile` passed the container that starts.
        (
            Step::Start(container),
            Some(Reconciled {
                git,
                git_bound,
                remade,
                ..
            }),
        ) => {
            // The engine starts no bind of a missing source.
            make_login_folders(plan)?;
            if let Some(Remade { host, own, at_top }) = &remade {
                crate::claude_data::remake(host, own)?;
                // An entry of the host's folder that went, or became a symbolic link, since the
                // container was created fails its start by name
                // (OPS-claude-data-kept-per-workspace §6).
                crate::claude_data::still_there(at_top)?;
            }
            match &git {
                Some(git) if git_bound => plan.git_copy.write_for(git, &plan.name)?,
                // Only Brood's own volume is written: one without the label is none of Brood's,
                // and a container that binds its copy from another folder `brood/git` makes no
                // such volume either (SEC-git-config-in-a-volume §5, §17).
                Some(git) if *git != crate::git_config::Git::None => {
                    // Read first: a git profile that is gone refuses the start either way (§12).
                    let archive = plan.git_copy.volume_archive(git, &plan.name)?;
                    let volumes = backend.volumes().await?;
                    if Kind::Git.has_own(&volumes, &plan.name) {
                        crate::git_config::pull_writer(backend, &plan.name).await?;
                        crate::git_config::write_volume(backend, &plan.name, archive).await?;
                    } else {
                        progress(Phase::NotApplied(format!(
                            "git's configuration, which brood writes before a start only into its \
                             own volume {}: the container has none with the label {}, and starts \
                             with what it has; {}",
                            Kind::Git.volume(&plan.name),
                            SOURCE_LABEL,
                            anew(plan, "")
                        )));
                    }
                }
                _ => {}
            }
            display.refresh();
            if let Some(command) = &decision.host_command {
                run_on_host(command, plan.kind.host_folder(), progress).await?;
            }
            progress(Phase::Starting);
            backend.start(&container).await?;
            (container, Outcome::Started)
        }
        // `reconcile` runs for every container that starts, so none starts unreconciled.
        (Step::Start(container), None) => {
            return Err(CoreError::Workspace(format!(
                "the container {container} of {} was not reconciled before its start",
                plan.name
            )));
        }
        (Step::Create, _) => {
            let (old, aside) = (replacing.old, replacing.aside);
            let command = decision.host_command.as_ref();
            let created = create(
                backend,
                plan,
                command,
                &display,
                old,
                aside.as_ref(),
                progress,
            )
            .await;
            if let Some(aside) = &aside
                && let Err(e) = aside.end(backend, created.is_err()).await
            {
                progress(Phase::NotApplied(format!(
                    "the names of the images the rebuild replaced, which stay as {}: {e}",
                    crate::aside::REPOSITORY
                )));
            }
            (created?, Outcome::Created)
        }
    };
    let d = &plan.definition;
    let at_start = d.variables_at_start.clone();
    // The marker is read only where it decides anything.
    let created_before = outcome != Outcome::Created
        && !d.lifecycle.create().is_empty()
        && created_before(backend, &container).await?;
    let (create_commands, start_commands) = commands(&d.lifecycle, outcome, created_before);
    // Those of a new container were asked for with its mounts. What `decide` could not know yet is
    // that the create commands run again.
    if plan.kind.from_url() && outcome != Outcome::Created && !create_commands.is_empty() {
        let run = [&at_start.create, &at_start.start];
        let clone = (!plan.kind.in_volume()).then(|| Path::new(&plan.source));
        host_access::refuse_variables(d, run, &plan.request.allowed, clone)?;
    }
    Ok(Up {
        name: plan.name.clone(),
        source: plan.source.clone(),
        container,
        folder: d.workspace_folder.clone(),
        user: d.remote_user.clone().or(d.container_user.clone()),
        outcome,
        logins,
        create_commands,
        start_commands,
    })
}

/// Creates and starts the container of `plan`, its image pulled or built first, and returns its id.
/// The container `replaced` goes once the engine took one like the new one. `aside` holds the
/// images of a rebuild without the cache. It runs four steps in this order, each with what the one
/// before it returns: `prepare_image`, `prepare_volumes`, `replace_old`, and `create_new`
/// (API-workspace-rebuilt-from-its-definition §4).
async fn create<B: Backend>(
    backend: &B,
    plan: &Plan,
    host_command: Option<&Command>,
    display: &crate::display::Start,
    replaced: Option<&Workspace>,
    aside: Option<&Aside>,
    progress: Progress<'_>,
) -> Result<String, CoreError> {
    let writer = replaced.filter(|old| old.state == "running");
    let writer = writer.map(|old| old.container.as_str());
    let ready = prepare_image(
        backend,
        plan,
        host_command,
        display,
        writer,
        aside,
        progress,
    );
    let ready = ready.await?;
    let volumes = prepare_volumes(backend, plan, &ready).await;
    replace_old(backend, plan, &ready, replaced, volumes).await?;
    create_new(backend, plan, ready, replaced.is_some(), display, progress).await
}

/// What the new container of a plan is created from, once its image is there: its spec, the
/// labels of Brood's that its image carries and the container was not given, the archive git's
/// volume is written with, and the old container held still while it is replaced.
struct Ready<'a> {
    spec: ContainerSpec,
    /// Each label of Brood's from the image that the container was not given, emptied.
    foreign: HashMap<String, String>,
    /// What the volume of git's configuration is written with; none without one.
    git_archive: Option<Vec<u8>>,
    /// The old container that writes to its clone on the host, held still from here on.
    held: Option<&'a str>,
}

/// The first step of `create`: the image pulled or built, its Features installed, the host command
/// run, the container's spec made with the display and the security option of its host binds, and
/// an old `writer` of a clone on the host held still.
async fn prepare_image<'a, B: Backend>(
    backend: &B,
    plan: &Plan,
    host_command: Option<&Command>,
    display: &crate::display::Start,
    writer: Option<&'a str>,
    aside: Option<&Aside>,
    progress: Progress<'_>,
) -> Result<Ready<'a>, CoreError> {
    // The image of the Definition: pulled, or built from its Dockerfile where the engine
    // lacks it (ARC-images-built-from-dockerfile).
    let mut definition = plan.definition.clone();
    if definition.build.is_some() {
        // A Definition from a Git URL reads nothing outside its clone into the build.
        let bounds = match &plan.kind {
            SourceKind::VolumeClone { .. } => {
                build::Bounds::Clone(plan.name.clone(), writer.map(String::from))
            }
            SourceKind::HostClone(folder) => build::Bounds::Folder(folder.clone()),
            SourceKind::Folder(_) => build::Bounds::Host,
        };
        definition.image =
            build::image(backend, &plan.definition, &bounds, aside, progress).await?;
    } else {
        progress(Phase::Pulling(definition.image.clone()));
        match aside {
            Some(_) => backend.pull_anew(&definition.image).await?,
            None => backend.pull(&definition.image).await?,
        }
    }
    // The image with the Definition's Features installed, built where the engine lacks
    // it (ARC-features-fetched-and-committed).
    // A bind of a host folder under a rootful engine, or under one that keeps the host
    // user's ID in the container (ARC-host-ids-for-remote-user §1).
    let bound = plan.definition.workspace_mount.kind == crate::MountKind::Bind;
    let keep_id = bound && plan.host_ids.is_some() && backend.keep_id().await?;
    let ids = match plan.host_ids {
        Some(ids) if bound && (keep_id || !backend.rootless().await?) => Some(ids),
        _ => None,
    };
    let brought = plan
        .programs
        .brought(backend, &definition, progress)
        .await?;
    let derived = features::derive(backend, &definition, ids, &brought, aside, progress).await?;
    for line in derived.replaced {
        progress(Phase::FeaturesReplaced(line));
    }
    if plan.kind.from_url() {
        let own = plan.kind.in_volume().then_some(plan.name.as_str());
        crate::mount_rules::features(&derived.mounts, own)?;
    }
    for line in derived.not_applied {
        progress(Phase::NotApplied(line));
    }
    make_login_folders(plan)?;
    // What the volume of git's configuration is written with, read before anything is replaced
    // (SEC-git-config-in-a-volume §6).
    let git_archive = match plan.git() {
        crate::git_config::Git::None => None,
        git => Some(plan.git_copy.volume_archive(&git, &plan.name)?),
    };
    if let Some(command) = host_command {
        run_on_host(command, plan.kind.host_folder(), progress).await?;
    }
    progress(Phase::Creating);
    let mut container_spec = spec(plan);
    container_spec.image = derived.image;
    // The image holds what its Dockerfile and its Features set, which are of the Definition too
    // (OPS-one-collector-shown-per-signal §8).
    let held = backend.image(&container_spec.image).await?;
    let held = held.unwrap_or_default();
    let in_image = |name: &str| held.env.iter().any(|h| h.split('=').next() == Some(name));
    container_spec.env.retain(|pair| {
        let name = pair.split('=').next().unwrap_or_default();
        let of_brood = plan.filled.telemetry.iter().any(|(n, _)| n == name)
            && !definition.container_env.contains_key(name);
        !of_brood || !in_image(name)
    });
    if in_image(COLLECTOR_VARIABLE) && !definition.container_env.contains_key(COLLECTOR_VARIABLE) {
        container_spec
            .labels
            .remove(crate::labels::COLLECTOR_PORT_LABEL);
    }
    // The host user is the remote user's UID in the container, where it took the IDs
    // (ARC-host-ids-for-remote-user §2).
    if keep_id && derived.ids.is_some() {
        container_spec.userns = Some("keep-id".into());
    }
    // A container has its image's labels too, and a repository writes its Dockerfile. So each of
    // Brood's that this container was not given is emptied, and none speaks for Brood. The two that
    // Brood writes into the image it derives stay: they tell what it holds, and decide nothing
    // here.
    let of_image = [crate::labels::FEATURES_LABEL, crate::labels::IDS_KEPT_LABEL];
    let foreign = held.labels.into_keys();
    let is_brood_key = |l: &String| l.starts_with(crate::labels::PREFIX);
    let foreign = foreign.filter(|l| is_brood_key(l) && !of_image.contains(&l.as_str()));
    let foreign: HashMap<String, String> = foreign.map(|l| (l, String::new())).collect();
    for (label, empty) in &foreign {
        let own = &mut container_spec.labels;
        own.entry(label.clone()).or_insert_with(|| empty.clone());
    }
    display.give(backend, &mut container_spec, progress).await?;
    for line in merge_mounts(&mut container_spec.mounts, derived.mounts) {
        progress(Phase::NotApplied(line));
    }
    // Every bind is known here: the folder, `mounts`, the logins, and the display
    // (SEC-selinux-off-and-no-relabel §2).
    if crate::label_off_for_host_binds(backend, &mut container_spec).await? {
        progress(Phase::SelinuxOff);
    }
    // An old container that writes to its clone on the host holds still from here on. Otherwise it
    // could make the create fail once it is gone, and without it the clone would pass for a local
    // folder (SEC-host-access-asked-each-start §10).
    let held = writer.filter(|_| plan.kind.on_host());
    if let Some(writer) = held {
        build::hold_still(backend, writer).await?;
    }
    Ok(Ready {
        spec: container_spec,
        foreign,
        git_archive,
        held,
    })
}

/// The second step of `create`: the container's mounts judged once more by the rules of a mount
/// from the host, then the volumes of git's configuration and of Claude Code's data, made before
/// any container mounts them, the trial's included.
async fn prepare_volumes<B: Backend>(
    backend: &B,
    plan: &Plan,
    ready: &Ready<'_>,
) -> Result<(), CoreError> {
    if plan.kind.from_url() {
        crate::mount_rules::moved(&plan.definition)?;
    }
    // Every source's mounts are judged once more, Brood's own among them, before a volume or
    // container of it is made, or an old container goes (SEC-home-via-workspace-and-logins §4).
    let made = (&ready.spec.mounts[..], &ready.spec.labels);
    crate::mount_rules::new_container(&plan.held, &plan.name, &plan.definition, made)?;
    // The volume of git's configuration is made before any container mounts it, the trial's
    // included, so that the engine makes none without its label; it is written once no old
    // container runs on it (SEC-git-config-in-a-volume §5, §6).
    // The image that writes it is pulled here too, so that a rebuild that cannot write it
    // keeps its old container.
    if ready.git_archive.is_some() {
        Kind::Git.create(backend, &plan.name, &plan.source).await?;
        crate::git_config::pull_writer(backend, &plan.name).await?;
    }
    // The volume of Claude Code's data is made before any container mounts it too, the
    // trial's included, since the engine would make it without the label that the next start
    // asks of it (OPS-claude-data-kept-per-workspace §3, §8).
    if plan.logins.claude_volume.is_some() {
        Kind::ClaudeData
            .create(backend, &plan.name, &plan.source)
            .await?;
    }
    Ok(())
}

/// The third step of `create`: the old container `replaced` goes, once a trial of the new one
/// showed that the engine takes it. Where the `volumes` before it or this step fail, the old
/// container held still is resumed.
async fn replace_old<B: Backend>(
    backend: &B,
    plan: &Plan,
    ready: &Ready<'_>,
    replaced: Option<&Workspace>,
    volumes: Result<(), CoreError>,
) -> Result<(), CoreError> {
    let replace = async {
        volumes?;
        // What only the engine's create refuses, such as a mount of a missing folder, shows on a
        // container that is no Workspace's and never starts. So the old one goes only once nothing
        // of the Definition can fail, and no two carry one Workspace's labels
        // (API-workspace-rebuilt-from-its-definition §4).
        if let Some(old) = replaced {
            let mut trial = ready.spec.clone();
            trial.labels = ready.foreign.clone();
            trial.labels.extend(crate::labels::of_helper("rebuild"));
            let trial = backend.create(trial).await?;
            backend.remove(&trial).await?;
            if plan.kind.from_url() {
                crate::mount_rules::moved(&plan.definition)?;
            }
            backend.remove(&old.container).await?;
        }
        Ok::<_, CoreError>(())
    }
    .await;
    if let Err(e) = replace {
        if let Some(writer) = ready.held
            && let Err(paused) = backend.unpause(writer).await
        {
            return Err(refuse(format!(
                "{e}; and brood could not resume the old container: {paused}"
            )));
        }
        return Err(e);
    }
    Ok(())
}

/// The fourth step of `create`: once the old container is gone, git's volume written for the new
/// one or removed where it has none, the old display forgotten, and the new container created,
/// started, and given what its remote user needs. `replaced` says whether an old one went.
async fn create_new<B: Backend>(
    backend: &B,
    plan: &Plan,
    ready: Ready<'_>,
    replaced: bool,
    display: &crate::display::Start,
    progress: Progress<'_>,
) -> Result<String, CoreError> {
    let Ready {
        spec: container_spec,
        git_archive,
        ..
    } = ready;
    // The state folder of the plan's environment, which is the process's for a start of the CLI
    // or of `brood serve`.
    if replaced && !display.is_given() {
        crate::display::forget_in(plan.held.state.as_deref(), &plan.name);
    }
    // An old container that was not held still, that of a clone in the volume or one started since
    // the rebuild began, ran until now, and changes no link any more.
    if plan.kind.from_url() {
        crate::mount_rules::moved(&plan.definition)?;
    }
    // The old container is gone: the volume of git's configuration is written for the new one,
    // or goes where the new one has none (SEC-git-config-in-a-volume §6, §13).
    match git_archive {
        Some(archive) => crate::git_config::write_volume(backend, &plan.name, archive).await?,
        None if replaced => {
            if let Err(e) = Kind::Git.remove(backend, &plan.name).await {
                progress(Phase::NotApplied(format!(
                    "the removal of the volume {}, which stays: {e}",
                    Kind::Git.volume(&plan.name)
                )));
            }
        }
        None => {}
    }
    // Each folder of a login's mount that the image lacks, the engine makes as root at the start
    // (SEC-logins-host-or-none-chosen §3).
    let made = made_by_engine(backend, &container_spec, &plan.logins.owned).await?;
    crate::claude_data::still_there(&plan.logins.read_only)?;
    let container = backend.create(container_spec).await?;
    progress(Phase::Starting);
    backend.start(&container).await?;
    let needs_user =
        !made.is_empty() || plan.kind.in_volume() || plan.logins.claude_volume.is_some();
    let user = match needs_user {
        true => remote_user(backend, &container, &plan.definition).await?,
        false => None,
    };
    give_made(backend, &container, &made, user.as_deref()).await?;
    if plan.kind.in_volume() {
        progress(Phase::GivingClone);
        give_clone(
            backend,
            &container,
            &plan.name,
            &plan.definition,
            user.as_deref(),
        )
        .await?;
    }
    if let Some((_, target)) = &plan.logins.claude_volume {
        give_tree(backend, &container, target, user.as_deref()).await?;
    }
    Ok(container)
}

/// Makes the login folders and files the engine needs: it binds no missing source.
fn make_login_folders(plan: &Plan) -> Result<(), CoreError> {
    crate::paths::create_missing(&plan.logins.folders)?;
    crate::paths::create_missing_files(&plan.logins.files)
}

/// How a start goes on with the Workspace of its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// No Workspace has the name: a container is created.
    Create,
    /// The Workspace's container, created or exited, starts again.
    Start(String),
    /// The Workspace's container runs already.
    Running(String),
}

/// What a start does, decided from the plan and the Workspace of its name before the engine
/// pulls, installs, or creates anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub step: Step,
    /// The `initializeCommand` to run on the host before the create or the start; none for a
    /// running Workspace (SEC-lifecycle-and-host-commands §4).
    pub host_command: Option<Command>,
}

/// Decides how a start of `plan` goes on with `existing`, the Workspace of its name. It refuses
/// a name another source holds, a Workspace that is neither created, exited, nor running, and
/// the host command of a Git URL that the user did not ask for, where it would run (§4).
pub fn decide(plan: &Plan, existing: Option<&Workspace>) -> Result<Decision, CoreError> {
    let step = match existing {
        Some(other) if other.source != plan.source => return Err(taken(&plan.name, other)),
        Some(same) if same.state == "running" => Step::Running(same.container.clone()),
        Some(same) if matches!(same.state.as_str(), "created" | "exited") => {
            Step::Start(same.container.clone())
        }
        Some(same) => {
            // Without its container, a clone on the host would be a local folder.
            let way = match plan.kind.on_host() {
                true => format!(
                    "replace its container with `brood rebuild {} --force`, which ends its Sessions",
                    plan.name
                ),
                false => format!("remove its container {}", short(&same.container)),
            };
            return Err(refuse(format!(
                "the Workspace '{}' is {}, and brood starts only a created or exited one; try \
                 again, or {way}",
                plan.name, same.state
            )));
        }
        None => Step::Create,
    };
    decide_step(plan, step)
}

/// The refusals of `plan` for `step`, and the host command it runs: those of a new container, or
/// those of one that starts again or runs. A rebuild takes those of a new one, whatever state the
/// old one is in (API-workspace-rebuilt-from-its-definition §4).
pub(crate) fn decide_step(plan: &Plan, step: Step) -> Result<Decision, CoreError> {
    if let (Step::Create, Some(why)) = (&step, &plan.reaches_clones) {
        return Err(refuse(why.clone()));
    }
    if let (Step::Create, Some(access)) = (&step, &plan.host_access) {
        return Err(CoreError::HostAccess(Box::new(access.clone())));
    }
    // A new container of a Git URL reaches the host's ports only by this start's permission
    // (SEC-host-ports-allowed-per-start §4).
    let named = port_set(plan.definition.brood.host_ports.clone());
    if matches!(step, Step::Create)
        && plan.kind.from_url()
        && !plan.request.allow_host_ports
        && !named.is_empty()
    {
        return Err(CoreError::HostPorts {
            message: format!(
                "the definition of Workspace '{}' reaches {} of the host's loopback \
                 (customizations.brood.hostPorts), which a Git URL's Workspace reaches only by \
                 permission: `--allow-host-ports` allows them, or `allowHostPorts` in the API; \
                 read the definition first",
                plan.name,
                port_list(&named)
            ),
            ports: named,
        });
    }
    // The container keeps its mounts and its environment, but the folder, the user, and the start
    // command come from the Definition as it is now.
    if plan.kind.from_url() {
        let at_start = &plan.definition.variables_at_start;
        let read = match step {
            Step::Create => vec![],
            Step::Start(_) => vec![&at_start.always, &at_start.start],
            Step::Running(_) => vec![&at_start.always],
        };
        let clone = (!plan.kind.in_volume()).then(|| Path::new(&plan.source));
        host_access::refuse_variables(&plan.definition, read, &plan.request.allowed, clone)?;
    }
    let host_command = match step {
        Step::Running(_) => None,
        Step::Create | Step::Start(_) => plan.definition.lifecycle.initialize.clone(),
    };
    if let Some(command) = &host_command
        && plan.kind.from_url()
        && !plan.request.allow_host_command
    {
        // The definition may have changed since the user saw its command.
        let command = command.to_string();
        if plan.request.host_command.as_ref() != Some(&command) {
            let file = plan.definition.file.clone();
            return Err(CoreError::HostCommand { file, command });
        }
    }
    Ok(Decision { step, host_command })
}

/// Lifecycle commands, each with the property it comes from.
pub type NamedCommands = Vec<(String, Command)>;

/// The create and the start commands a start of `outcome` runs, each with its property: the
/// create commands until the marker says they succeeded once in the container, and the start
/// command at each start, and with the create commands (§3).
pub fn commands(
    lifecycle: &brood_devcontainer::Lifecycle,
    outcome: Outcome,
    created_before: bool,
) -> (NamedCommands, NamedCommands) {
    let named = |list: Vec<(&str, Command)>| {
        list.into_iter()
            .map(|(p, c)| (p.to_string(), c))
            .collect::<Vec<_>>()
    };
    let create = lifecycle.create();
    let needs_create = !create.is_empty() && (outcome == Outcome::Created || !created_before);
    let start = if outcome != Outcome::Running || needs_create {
        named(lifecycle.start())
    } else {
        Vec::new()
    };
    let create = if needs_create {
        named(create)
    } else {
        Vec::new()
    };
    (create, start)
}

/// Adds the Features' `mounts` to the Definition's. A mount of the Definition wins over a
/// Feature's at the same target; returns a line naming each Feature's mount it took the place
/// of. Targets compare by `paths::without_single_dots`, as the targets of the logins do
/// (API-definition-subset-grown-by-adrs §11).
pub fn merge_mounts(mounts: &mut Vec<crate::Mount>, features: Vec<crate::Mount>) -> Vec<String> {
    let target = |m: &crate::Mount| crate::paths::without_single_dots(&m.target);
    let mut not_applied = Vec::new();
    for mount in features {
        if mounts.iter().any(|m| target(m) == target(&mount)) {
            not_applied.push(format!(
                "a Feature's mount at {}, which a mount of the definition takes",
                mount.target
            ));
        } else {
            mounts.push(mount);
        }
    }
    not_applied
}

/// The file that records that a container's create commands succeeded
/// (SEC-lifecycle-and-host-commands §3).
pub const CREATED_MARKER: &str = "/var/lib/brood/created";

/// Whether the create commands succeeded in `container` before.
async fn created_before<B: Backend>(backend: &B, container: &str) -> Result<bool, CoreError> {
    let command = ["test", "-f", CREATED_MARKER].map(String::from).to_vec();
    let (code, _) = backend.run(container, command, Some("0".into())).await?;
    Ok(code == 0)
}

/// Records that the create commands succeeded in `container`, as root.
pub async fn mark_created<B: Backend>(backend: &B, container: &str) -> Result<(), CoreError> {
    let script = format!("mkdir -p /var/lib/brood && touch {CREATED_MARKER}");
    let command = vec!["/bin/sh".into(), "-c".into(), script];
    let (code, output) = backend.run(container, command, Some("0".into())).await?;
    if code != 0 {
        return Err(refuse(format!(
            "brood could not record the create commands as done: {}",
            output.trim()
        )));
    }
    Ok(())
}

/// Runs the host command in `folder`, reporting its output as it comes; one that fails is named
/// with its status (§4, §5).
async fn run_on_host(
    command: &Command,
    folder: Option<&Path>,
    progress: Progress<'_>,
) -> Result<(), CoreError> {
    let entries: Vec<(String, Vec<String>)> = match command {
        Command::Parallel(entries) => entries
            .iter()
            .filter_map(|(name, c)| {
                c.argv()
                    .map(|argv| (format!("initializeCommand {name}"), argv))
            })
            .collect(),
        simple => vec![(
            "initializeCommand".to_string(),
            simple.argv().unwrap_or_default(),
        )],
    };
    let runs = entries.into_iter().map(|(name, argv)| async move {
        progress(Phase::RunningCommand(name.clone()));
        let status = run_host_process(&argv, folder, progress)
            .await
            .map_err(|e| refuse(format!("the {name} could not start: {e}")))?;
        if status != 0 {
            return Err(refuse(format!("the {name} ended with {status}")));
        }
        Ok(())
    });
    for result in futures_util::future::join_all(runs).await {
        result?;
    }
    Ok(())
}

/// Runs `argv` on the host in `folder`, sending its output to `progress`; its exit status, or
/// 128 plus the signal that ended it.
async fn run_host_process(
    argv: &[String],
    folder: Option<&Path>,
    progress: Progress<'_>,
) -> std::io::Result<i32> {
    use tokio::io::AsyncReadExt;
    let Some((program, args)) = argv.split_first() else {
        return Ok(0);
    };
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        // A start that is dropped ends its host command too.
        .kill_on_drop(true)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    async fn pump(mut stream: impl tokio::io::AsyncRead + Unpin, progress: Progress<'_>) {
        let mut buffer = [0u8; 4096];
        while let Ok(n) = stream.read(&mut buffer).await {
            if n == 0 {
                break;
            }
            progress(Phase::Output(
                String::from_utf8_lossy(&buffer[..n]).into_owned(),
            ));
        }
    }
    tokio::join!(pump(stdout, progress), pump(stderr, progress));
    let status = child.wait().await?;
    use std::os::unix::process::ExitStatusExt;
    Ok(status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)))
}

/// Whether the remote user of `d` counts as root before the image is known: the Definition's
/// `remoteUser`, else its `containerUser`, and root where it names neither
/// (OPS-claude-data-kept-per-workspace §4).
fn is_root_user(d: &Definition) -> bool {
    d.remote_user
        .as_ref()
        .or(d.container_user.as_ref())
        .is_none_or(|user| user.is_empty() || crate::ids::is_root(user))
}

/// The remote user of a new container: the Definition's, otherwise the image's. `None` where it is
/// root, or the container does not say.
async fn remote_user<B: Backend>(
    backend: &B,
    container: &str,
    d: &Definition,
) -> Result<Option<String>, CoreError> {
    let user = match d.remote_user.as_ref().or(d.container_user.as_ref()) {
        Some(user) => user.clone(),
        None => {
            let (code, output) = backend
                .run(container, ["id", "-un"].map(String::from).to_vec(), None)
                .await?;
            if code != 0 {
                return Ok(None);
            }
            output.trim().to_string()
        }
    };
    Ok((!user.is_empty() && user != "root" && user != "0").then_some(user))
}

/// Each of `folders`, and each folder above one, that the image of `spec` lacks, from the top
/// down: the engine makes them as root for the mounts in them (SEC-logins-host-or-none-chosen §3).
/// The
/// stat goes to a container of the image alone, without a mount, which never starts: the engine's
/// stat of a container makes the targets of its binds first.
async fn made_by_engine<B: Backend>(
    backend: &B,
    spec: &ContainerSpec,
    folders: &[String],
) -> Result<Vec<String>, CoreError> {
    if folders.is_empty() {
        return Ok(Vec::new());
    }
    let mut bare = spec.clone();
    bare.mounts.clear();
    bare.devices.clear();
    bare.labels = crate::labels::of_helper("probe");
    let probe = backend.create(bare).await?;
    let mut made: Vec<String> = Vec::new();
    let mut stat = Ok(());
    'folders: for folder in folders {
        let mut path = PathBuf::from("/");
        for part in Path::new(folder).components().skip(1) {
            path.push(part);
            let text = path.display().to_string();
            if made.contains(&text) {
                continue;
            }
            match backend.file_size(&probe, &text).await {
                Ok(None) => made.push(text),
                Ok(Some(_)) => {}
                Err(e) => {
                    stat = Err(e);
                    break 'folders;
                }
            }
        }
    }
    // The stat's error is the cause; a failed removal is named beside it.
    match (stat, backend.remove(&probe).await) {
        (Ok(()), Ok(())) => Ok(made),
        (Ok(()), Err(e)) => Err(e),
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(left)) => Err(refuse(format!(
            "{e}; and brood could not remove the container {probe} it made to look: {left}"
        ))),
    }
}

/// Gives the folders `made` to the remote user of `container`, before any process of the user runs,
/// so that `gh` writes its own `config.yml` beside the bound `hosts.yml`. Only the folders
/// themselves change owner, never what is bound in them (SEC-logins-host-or-none-chosen §3).
async fn give_made<B: Backend>(
    backend: &B,
    container: &str,
    made: &[String],
    user: Option<&str>,
) -> Result<(), CoreError> {
    let Some(user) = user.filter(|_| !made.is_empty()) else {
        return Ok(());
    };
    let owner = format!("{user}:");
    let mut command = vec!["chown".to_string(), "-h".into(), owner];
    command.extend(made.iter().cloned());
    let (code, output) = backend.run(container, command, Some("0".into())).await?;
    if code != 0 {
        return Err(refuse(format!(
            "brood could not give {} to {user}: {}",
            made.join(", "),
            output.trim()
        )));
    }
    Ok(())
}

/// Gives a clone in the volume, cloned as root, to the remote user of a new container: the
/// Definition's, otherwise the image's. Only the clone's own mount is touched
/// (ARC-git-urls-cloned-by-helper §6, §7).
async fn give_clone<B: Backend>(
    backend: &B,
    container: &str,
    name: &str,
    d: &Definition,
    user: Option<&str>,
) -> Result<(), CoreError> {
    if d.workspace_mount.subpath.as_deref() != Some(name) {
        return Ok(());
    }
    give_tree(backend, container, &d.workspace_mount.target, user).await
}

/// Gives `folder` in `container`, and all in it, to the remote user `user`: a clone in the volume
/// (ARC-git-urls-cloned-by-helper §7), and the volume of Claude Code's data of a Workspace without
/// that login (OPS-claude-data-kept-per-workspace §8).
async fn give_tree<B: Backend>(
    backend: &B,
    container: &str,
    folder: &str,
    user: Option<&str>,
) -> Result<(), CoreError> {
    let Some(user) = user else {
        return Ok(());
    };
    // `-h` changes a link itself, never what it points to; `user:` gives its login group too.
    let owner = format!("{user}:");
    let command = ["chown", "-R", "-h", &owner, folder]
        .map(String::from)
        .to_vec();
    let (code, output) = backend.run(container, command, Some("0".into())).await?;
    if code != 0 {
        return Err(refuse(format!(
            "brood could not give {folder} to {user}: {}",
            output.trim()
        )));
    }
    Ok(())
}

/// A Workspace as `brood ls` shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub name: String,
    pub source: String,
    pub state: String,
    pub container: String,
    /// Whether its container was given the host's display (SEC-host-display-only-where-asked §5).
    pub display: bool,
    /// The logins its container was created with, as its label says.
    pub logins: Option<String>,
    /// The choice of git its container was created with, as its label says
    /// (SEC-git-config-in-a-volume §12).
    pub git: Option<String>,
    /// Its folder of Claude Code's data, as its label `brood.claudeData` says
    /// (OPS-claude-data-kept-per-workspace §2).
    pub claude_data: Option<String>,
    /// What a new container is asked for to keep the choices of this one, where it is gone
    /// (API-workspace-rebuilt-from-its-definition §5).
    pub again: crate::labels::Again,
}

/// The Workspaces on the engine, by name (ARC-record-labels-in-one-module §2).
pub async fn list<B: Backend>(backend: &B) -> Result<Vec<Workspace>, CoreError> {
    let mut workspaces: Vec<Workspace> = backend
        .list(NAME_LABEL)
        .await?
        .into_iter()
        .filter_map(|c| {
            // The display of a container before the label of the source is named to no start: the
            // list reads no folder (ARC-record-labels-in-one-module §10).
            let listed = crate::labels::Listed::of(&c.labels)?;
            Some(Workspace {
                name: listed.name,
                source: listed.source,
                state: c.state,
                container: c.id,
                display: listed.kept.display,
                logins: listed.logins,
                git: listed.git,
                claude_data: listed.claude_data,
                again: listed.again,
            })
        })
        .collect();
    workspaces.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(workspaces)
}

/// The Workspace named `name`, or an error that names `brood ls`.
pub async fn find<B: Backend>(backend: &B, name: &str) -> Result<Workspace, CoreError> {
    list(backend)
        .await?
        .into_iter()
        .find(|w| w.name == name)
        .ok_or_else(|| {
            refuse(format!(
                "no Workspace is named '{name}'; `brood ls` lists them"
            ))
        })
}

/// The first twelve characters of a container id, as the engine's own tools show it.
pub fn short(id: &str) -> &str {
    &id[..id.len().min(12)]
}

/// The file that names the current Workspace: `$XDG_STATE_HOME/brood/current`, or
/// `~/.local/state/brood/current` (ARC-record-labels-in-one-module §4).
pub fn current_file() -> Result<PathBuf, CoreError> {
    current_file_in(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"))
}

/// The file that names the current Workspace, for the given `XDG_STATE_HOME` and `HOME`; none
/// where neither names an absolute folder (SEC-home-via-workspace-and-logins §2).
pub fn current_file_in(
    state_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Result<PathBuf, CoreError> {
    let text =
        |v: &Option<std::ffi::OsString>| v.as_ref().and_then(|v| v.to_str()).map(String::from);
    let (state_home, home) = (text(&state_home), text(&home));
    let env = |name: &str| match name {
        "XDG_STATE_HOME" => state_home.clone(),
        "HOME" => home.clone(),
        _ => None,
    };
    let base =
        crate::xdg::state(&env).ok_or_else(|| refuse(crate::xdg::missing("XDG_STATE_HOME")))?;
    Ok(base.join("brood").join("current"))
}

/// Makes the Workspace `name` current, after checking that it exists.
pub async fn use_workspace<B: Backend>(
    backend: &B,
    name: &str,
    file: &Path,
) -> Result<Workspace, CoreError> {
    let workspace = find(backend, name).await?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(CoreError::Io)?;
    }
    std::fs::write(file, format!("{name}\n")).map_err(CoreError::Io)?;
    Ok(workspace)
}

/// Removes the container of the Workspace `name` with all it runs, and keeps what lies outside it:
/// its clone in `dc-projects` or its host folder, and its derived image (G-16). A Workspace that
/// was current is no longer, and its X11 cookie in Brood's state folder `state` goes. Returns the
/// Workspace removed.
pub(crate) async fn remove<B: Backend>(
    backend: &B,
    name: &str,
    file: &Path,
    state: Option<&Path>,
) -> Result<Workspace, CoreError> {
    let workspace = find(backend, name).await?;
    backend.remove(&workspace.container).await?;
    crate::display::forget_in(state, name);
    match std::fs::read_to_string(file) {
        Ok(current) if current.trim() == name => {
            std::fs::remove_file(file).map_err(CoreError::Io)?;
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(CoreError::Io(e)),
    }
    Ok(workspace)
}

/// Whether a container in `state` runs, is paused, or restarts, so that a stop changes it.
pub fn active(state: &str) -> bool {
    matches!(state, "running" | "paused" | "restarting")
}

/// Stops the container of `workspace` with all it runs, and keeps the container, so that
/// `brood up` starts it again. One that does not run stays as it is. Returns whether it stopped
/// one.
pub async fn stop<B: Backend>(backend: &B, workspace: &Workspace) -> Result<bool, CoreError> {
    if !active(&workspace.state) {
        return Ok(false);
    }
    backend.stop(&workspace.container).await?;
    Ok(true)
}

/// The container a command acts on, the one resolution of every command that acts in one.
///
/// - Given an argument, the container of the Workspace of that name. Where no Workspace carries
///   the name, the argument stays a container's name or id, as given. A container whose name is
///   another Workspace's name so reaches that Workspace.
/// - Given none, the current Workspace's container (ARC-record-labels-in-one-module
///   §6). Without a current Workspace, or where its container is gone or stopped, an error that
///   says so.
///
/// An engine that cannot list is an error, not a container's name.
pub async fn resolve<B: Backend>(
    backend: &B,
    given: Option<&str>,
    file: &Path,
) -> Result<String, CoreError> {
    if let Some(given) = given {
        return Ok(list(backend)
            .await?
            .into_iter()
            .find(|w| w.name == given)
            .map_or_else(|| given.to_string(), |w| w.container));
    }
    let name = match std::fs::read_to_string(file) {
        Ok(text) => text.trim().to_string(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(CoreError::Io(e)),
    };
    if name.is_empty() {
        return Err(refuse(
            "no Workspace given and no current Workspace; choose one with `brood use <name>`"
                .into(),
        ));
    }
    match list(backend).await?.into_iter().find(|w| w.name == name) {
        Some(workspace) if workspace.state != "running" => Err(refuse(format!(
            "the current Workspace '{name}' is {}; start it with `brood up {}`",
            workspace.state, workspace.source
        ))),
        Some(workspace) => Ok(workspace.container),
        None => Err(refuse(format!(
            "the current Workspace '{name}' has no container any more; choose another with \
             `brood use <name>`"
        ))),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    //! Verifies: ARC-workspace-paths-and-clone-targets API-definition-subset-grown-by-adrs G-9
    //! Verifies: ARC-record-labels-in-one-module ARC-backends-open-to-new-operations
    //! Verifies: ARC-record-labels-in-one-module
    //! Verifies: SEC-logins-host-or-none-chosen ARC-git-urls-cloned-by-helper G-6
    //! Verifies: API-definition-subset-grown-by-adrs ARC-features-fetched-and-committed
    //! Verifies: SEC-lifecycle-and-host-commands G-11
    use super::*;
    use crate::fake::FakeBackend;
    use crate::labels::*;
    use crate::trust::Trusted;
    use crate::{ContainerSummary, MountKind};
    use std::collections::BTreeMap;

    impl FakeBackend {
        /// A fake with one container per `(id, name, source)`, all running.
        fn with(workspaces: &[(&str, &str, &str)]) -> Self {
            let containers: Vec<ContainerSummary> = workspaces
                .iter()
                .map(|(id, name, source)| ContainerSummary {
                    id: id.to_string(),
                    labels: HashMap::from([
                        (NAME_LABEL.to_string(), name.to_string()),
                        (SOURCE_LABEL.to_string(), source.to_string()),
                    ]),
                    state: "running".into(),
                })
                .collect();
            Self {
                containers: containers.into(),
                ..Default::default()
            }
        }
    }

    /// `start`, with a data folder of Claude Code of each call's own: the tests start one name from
    /// several sources, which a folder's record would refuse (OPS-claude-data-kept-per-workspace
    /// §3). A container started again finds its own by its label.
    async fn start<'b, B: Backend + 'b>(
        connect: impl FnOnce() -> Result<&'b B, CoreError>,
        source: &str,
        into: Option<&Path>,
        host_user: &str,
        env: &(dyn Fn(&str) -> Option<String> + Sync),
        request: impl Into<Settled>,
        progress: Progress<'_>,
    ) -> Result<Up, CoreError> {
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let data = format!("{}/{call}", no_env("XDG_DATA_HOME").unwrap_or_default());
        let own = move |name: &str| match name {
            "XDG_DATA_HOME" => Some(data.clone()),
            name => env(name),
        };
        super::start(connect, source, into, host_user, &own, request, progress).await
    }

    /// No variable but a `HOME` of the tests' own, where the logins' folders are made, and an
    /// `XDG_DATA_HOME` of each test's own, by the name of its thread, so that the folders of
    /// Claude Code's data of two tests' Workspaces of one name do not meet.
    pub(crate) fn no_env(name: &str) -> Option<String> {
        let temp = std::env::temp_dir();
        match name {
            "HOME" => Some(temp.join(format!("brood-ws-home-{}", std::process::id()))),
            "XDG_DATA_HOME" => {
                let test = std::thread::current()
                    .name()
                    .unwrap_or("main")
                    .replace("::", "-");
                Some(temp.join(format!("brood-ws-data-{}/{test}", std::process::id())))
            }
            _ => None,
        }
        .map(|path| path.display().to_string())
    }

    /// A fresh, canonical folder `<tmp>/<case>/<name>` holding `definition` as its
    /// `.devcontainer/devcontainer.json`.
    pub(crate) fn folder(case: &str, name: &str, definition: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("brood-ws-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // A fresh source leaves no folder of Claude Code's data of its name from an earlier one
        // of this test (OPS-claude-data-kept-per-workspace §3).
        if let Some(data) = crate::claude_data::default_folder(&no_env) {
            let _ = std::fs::remove_dir_all(data.join(name));
            let _ = std::fs::remove_file(data.join(format!("{name}.brood-source")));
        }
        let dir = root.join(name);
        std::fs::create_dir_all(dir.join(".devcontainer")).unwrap();
        std::fs::write(dir.join(".devcontainer/devcontainer.json"), definition).unwrap();
        std::fs::canonicalize(dir).unwrap()
    }

    const IMAGE: &str = r#"{ "image": "debian:bookworm-slim" }"#;

    /// Gives the folder `dir` a repository with a GitHub remote, so that `logins.gh` `auto` gives
    /// its Workspace `gh`'s login.
    pub(crate) fn on_github(dir: &Path) {
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        let config = "[remote \"origin\"]\n\turl = https://github.com/me/alpha.git\n";
        std::fs::write(dir.join(".git/config"), config).unwrap();
    }

    #[test]
    fn a_folder_names_its_workspace() {
        assert_eq!(name_of_folder(Path::new("/src/brood")).unwrap(), "brood");
        assert_eq!(
            name_of_folder(Path::new("/src/my_app-2.0")).unwrap(),
            "my_app-2.0"
        );
    }

    #[test]
    fn a_ticket_workspace_is_repo_dash_dash_ticket() {
        let ticket = Path::new("docs/plan/workspaces-and-agents/05-up-ls-use.md");
        assert_eq!(ticket_name("brood", ticket).unwrap(), "brood--05-up-ls-use");
    }

    #[test]
    fn names_outside_the_rule_are_refused_not_rewritten() {
        for bad in ["my app", "-lead", ".hidden", "über", "a/b", ""] {
            let error = checked_name(bad).unwrap_err().to_string();
            assert!(error.contains("rename the folder"), "{bad}: {error}");
        }
        assert!(checked_name(&"a".repeat(63)).is_ok());
        assert!(checked_name(&"a".repeat(64)).is_err());
    }

    #[test]
    fn a_trailing_slash_or_dot_dot_names_the_same_source() {
        let source = folder("slash", "alpha", IMAGE);
        let plain = plan(&source, &no_env).unwrap();
        let slash = plan(Path::new(&format!("{}/", source.display())), &no_env).unwrap();
        let dotdot = plan(&source.join("..").join("alpha"), &no_env).unwrap();
        assert_eq!(slash, plain);
        assert_eq!(dotdot, plain);
    }

    #[test]
    fn the_container_carries_the_definition_and_the_labels() {
        let source = folder(
            "spec",
            "alpha",
            r#"{
                "image": "debian:bookworm-slim",
                "containerUser": "root",
                "remoteUser": "dev",
                "containerEnv": { "A": "1" },
                "remoteEnv": { "B": "2", "C": null },
                "mounts": [ "type=volume,source=cache,target=/cache" ]
            }"#,
        );
        on_github(&source);
        let spec = spec(&plan(&source, &no_env).unwrap());
        assert_eq!(spec.image, "debian:bookworm-slim");
        assert_eq!(spec.user.as_deref(), Some("root"));
        // The logins a local folder's Workspace shares follow the Definition's own.
        assert_eq!(
            spec.env,
            [
                "A=1",
                "CLAUDE_CONFIG_DIR=/brood/claude",
                "GH_CONFIG_DIR=/brood/gh",
                // git reads the host's configuration at the system level, and `gh` is its helper
                // for GitHub (SEC-git-config-in-a-volume §9, §11).
                "GIT_CONFIG_SYSTEM=/brood/git/host/system",
                "GIT_CONFIG_COUNT=4",
                "GIT_CONFIG_KEY_0=credential.https://github.com.helper",
                "GIT_CONFIG_VALUE_0=",
                "GIT_CONFIG_KEY_1=credential.https://github.com.helper",
                "GIT_CONFIG_VALUE_1=!gh auth git-credential",
                "GIT_CONFIG_KEY_2=credential.https://gist.github.com.helper",
                "GIT_CONFIG_VALUE_2=",
                "GIT_CONFIG_KEY_3=credential.https://gist.github.com.helper",
                "GIT_CONFIG_VALUE_3=!gh auth git-credential"
            ]
        );
        assert_eq!(spec.working_dir, "/workspaces/alpha");
        assert_eq!(spec.mounts.len(), 5);
        let git = &spec.mounts[4];
        assert!(git.target == "/brood/git" && git.read_only, "{git:?}");
        assert_eq!(git.source.as_deref(), Some("brood-git-alpha"));
        assert_eq!(git.kind, MountKind::Volume);
        assert_eq!(spec.labels[crate::labels::GIT_LABEL], "host");
        assert_eq!(spec.mounts[0].kind, MountKind::Bind);
        assert_eq!(
            spec.mounts[0].source.as_deref(),
            Some(source.to_str().unwrap())
        );
        assert_eq!(spec.mounts[0].target, "/workspaces/alpha");
        assert_eq!(spec.mounts[1].target, "/cache");
        assert_eq!(spec.labels[NAME_LABEL], "alpha");
        assert_eq!(spec.labels[SOURCE_LABEL], source.display().to_string());
        let metadata: serde_json::Value =
            serde_json::from_str(&spec.labels[METADATA_LABEL]).unwrap();
        assert_eq!(
            metadata,
            serde_json::json!([{ "remoteUser": "dev", "remoteEnv": { "B": "2", "C": null } }])
        );
    }

    #[test]
    fn the_remote_user_falls_back_to_the_container_user() {
        let source = folder(
            "user",
            "alpha",
            r#"{ "image": "debian", "containerUser": "node" }"#,
        );
        let spec = spec(&plan(&source, &no_env).unwrap());
        assert_eq!(spec.labels[METADATA_LABEL], r#"[{"remoteUser":"node"}]"#);
    }

    #[test]
    fn a_local_feature_is_refused_by_name_before_the_engine() {
        let source = folder(
            "features",
            "alpha",
            r#"{ "image": "debian", "features": { "./local-feature": {} } }"#,
        );
        let error = plan(&source, &no_env).unwrap_err().to_string();
        assert!(error.contains("./local-feature"), "{error}");
        let bad = folder(
            "badvalue",
            "alpha",
            r#"{ "image": "debian", "containerEnv": [] }"#,
        );
        let error = plan(&bad, &no_env).unwrap_err().to_string();
        assert!(
            error.starts_with(&format!(
                "{}: containerEnv:",
                bad.join(".devcontainer/devcontainer.json").display()
            )),
            "{error}"
        );
    }

    #[tokio::test]
    async fn up_starts_a_definition_with_a_feature_from_its_derived_image() {
        let source = folder(
            "feature-up",
            "alpha",
            r#"{ "image": "debian", "features": { "ghcr.io/devcontainers/features/github-cli:1": {} } }"#,
        );
        let digest = format!("sha256:{}", "ab".repeat(32));
        let backend = FakeBackend {
            log: format!("{digest}\n"),
            ..Default::default()
        };
        let mut archive = tar::Builder::new(Vec::new());
        let text = br#"{ "id": "github-cli" }"#;
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_cksum();
        archive
            .append_data(&mut header, "devcontainer-feature.json", &text[..])
            .unwrap();
        backend.files.lock().unwrap().insert(
            format!("/features/{}/devcontainer-feature.json", "ab".repeat(32)),
            archive.into_inner().unwrap(),
        );
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        let up = up_with(&backend, plan(&source, &no_env).unwrap(), &progress)
            .await
            .unwrap();
        assert_eq!(up.outcome, Outcome::Created);
        let created = backend.created.lock().unwrap();
        let workspace = created.last().unwrap();
        assert!(
            workspace.image.starts_with("brood-features:"),
            "{}",
            workspace.image
        );
        assert_eq!(workspace.labels[NAME_LABEL], "alpha");
        assert_eq!(
            *phases.lock().unwrap(),
            [
                "logins-by-remote",
                "claude-data",
                "pulling",
                "fetching-feature",
                "installing-feature",
                "creating",
                "starting"
            ]
        );
    }

    // Verifies: OPS-programs-current-from-host-copies G-9
    #[tokio::test]
    async fn the_feature_of_gh_is_left_out_only_where_the_host_has_a_copy_to_place() {
        let root = folder(
            "gh-copy",
            "alpha",
            r#"{ "image": "debian", "features": { "ghcr.io/devcontainers/features/github-cli:1": {} } }"#,
        );
        let cache = root.parent().unwrap().join("cache");
        let home = root.parent().unwrap().display().to_string();
        let env = |name: &str| match name {
            "HOME" => Some(home.clone()),
            "XDG_CACHE_HOME" => Some(cache.display().to_string()),
            _ => None,
        };
        let started = async |with_gh| {
            let backend = FakeBackend {
                log: format!("sha256:{}\n", "a".repeat(64)),
                ..FakeBackend::default()
            };
            let image = crate::ImageInfo {
                id: "id-debian".into(),
                architecture: "amd64".into(),
                ..Default::default()
            };
            backend
                .images
                .lock()
                .unwrap()
                .insert("debian".into(), image);
            let request = Request {
                logins: Some(Logins::NONE),
                with_gh,
                ..Default::default()
            };
            let phases = std::sync::Mutex::new(Vec::new());
            let note = |p: Phase| phases.lock().unwrap().push(p.key());
            // Without the copy, the fake holds no Feature to install, and the start ends there.
            let source = root.to_str().unwrap();
            let up = start(|| Ok(&backend), source, None, "1:1", &env, request, &note).await;
            (up.is_ok(), phases.into_inner().unwrap())
        };
        // This host has no curl and no copy.
        let (up, phases) = started(true).await;
        assert!(!up && phases.contains(&"fetching-feature"), "{phases:?}");
        assert!(!phases.contains(&"features-replaced"), "{phases:?}");

        let kept = cache.join("brood/gh/linux_amd64");
        std::fs::write(kept.join("2.108.0"), "packed").unwrap();
        let sum = "88cb8a087b6e8cebfc9ae5602f5a2159a6bcf923e7f2c56809bcda6cad1727a7";
        std::fs::write(kept.join("2.108.0.sha256"), sum).unwrap();
        let (up, phases) = started(true).await;
        assert!(up && phases.contains(&"features-replaced"), "{phases:?}");
        assert!(!phases.contains(&"fetching-feature"), "{phases:?}");
        // Not asked for gh, Brood leaves the Feature in.
        let (up, phases) = started(false).await;
        assert!(!up && phases.contains(&"fetching-feature"), "{phases:?}");
        assert!(!phases.contains(&"features-replaced"), "{phases:?}");
    }

    #[tokio::test]
    async fn a_definitions_mount_wins_over_a_features_at_the_same_target() {
        let source = folder(
            "feature-mount",
            "alpha",
            r#"{ "image": "debian",
                 "mounts": [ "type=volume,source=mine,target=/cache/" ],
                 "features": { "ghcr.io/devcontainers/features/github-cli:1": {} } }"#,
        );
        let digest = format!("sha256:{}", "ef".repeat(32));
        let backend = FakeBackend {
            log: format!("{digest}\n"),
            ..Default::default()
        };
        backend.files.lock().unwrap().insert(
            format!("/features/{}/devcontainer-feature.json", "ef".repeat(32)),
            archive(
                "devcontainer-feature.json",
                r#"{ "id": "gh", "mounts": [ "type=volume,source=theirs,target=/cache" ] }"#,
            ),
        );
        let notes = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| {
            if let Phase::NotApplied(text) = p {
                notes.lock().unwrap().push(text);
            }
        };
        up_with(&backend, plan(&source, &no_env).unwrap(), &progress)
            .await
            .unwrap();
        let created = backend.created.lock().unwrap();
        let caches: Vec<_> = created
            .last()
            .unwrap()
            .mounts
            .iter()
            .filter(|m| m.target.starts_with("/cache"))
            .map(|m| m.source.clone().unwrap())
            .collect();
        assert_eq!(caches, ["mine"]);
        assert!(notes.lock().unwrap()[0].contains("/cache"));
    }

    // Verifies: SEC-selinux-off-and-no-relabel G-9
    #[tokio::test]
    async fn a_mounts_relabel_option_is_named_as_not_applied_and_leaves_the_mount_as_without_it() {
        let definition = |at: [&str; 3]| {
            let [own, bind, volume] = at;
            format!(
                r#"{{ "image": "debian", "workspaceFolder": "/w",
                     "workspaceMount": "type=bind,source=/src,target=/w{own}",
                     "mounts": [ "type=bind,source=/host,target=/in{bind}",
                                 "type=volume,source=v,target=/v{volume}" ],
                     "features": {{ "ghcr.io/devcontainers/features/github-cli:1": {{}} }} }}"#
            )
        };
        let hex = "ef".repeat(32);
        let mut created = Vec::new();
        // Each option and target, on an engine with and without SELinux.
        for (at, feature, selinux) in [
            (["", "", ""], "", false),
            ([",z", ",Z", ",relabel=private"], ",relabel=shared", false),
            (["", "", ""], "", true),
            ([",z", ",Z", ",relabel=private"], ",relabel=shared", true),
        ] {
            let source = folder("relabel", "alpha", &definition(at));
            let backend = FakeBackend {
                log: format!("sha256:{hex}\n"),
                selinux,
                ..Default::default()
            };
            backend.files.lock().unwrap().insert(
                format!("/features/{hex}/devcontainer-feature.json"),
                archive(
                    "devcontainer-feature.json",
                    &format!(
                        r#"{{ "id": "gh", "mounts": [ "type=volume,source=c,target=/c{feature}" ] }}"#
                    ),
                ),
            );
            let notes = std::sync::Mutex::new(Vec::new());
            let progress = |p: Phase| {
                if let Phase::NotApplied(text) = p {
                    notes.lock().unwrap().push(text);
                }
            };
            up_with(&backend, plan(&source, &no_env).unwrap(), &progress)
                .await
                .unwrap();
            created.push(backend.created.lock().unwrap().last().unwrap().clone());
            let notes = notes.into_inner().unwrap();
            for (option, target) in at
                .iter()
                .copied()
                .zip(["/w", "/in", "/v"])
                .chain([(feature, "/c")])
            {
                let option = option.trim_start_matches(',');
                let named = notes
                    .iter()
                    .any(|n| n.contains(&format!("'{option}'")) && n.contains(target));
                assert_eq!(named, !option.is_empty(), "{option} at {target}: {notes:?}");
            }
        }
        // What reaches the engine holds no trace of the options.
        assert_eq!(created[0], created[1]);
        assert_eq!(created[2], created[3]);
    }

    // Verifies: SEC-selinux-off-and-no-relabel G-9
    #[tokio::test]
    async fn a_relabel_option_is_named_at_each_later_start_from_every_source() {
        let definition = r#"{ "image": "debian", "mounts": [ "source=v,target=/v,z" ] }"#;
        let names_it =
            |notes: &[String]| notes.iter().any(|n| n.contains("'z'") && n.contains("/v"));
        // A stopped Workspace, of a local folder, a clone in the volume, and one in a host folder.
        for (source, _, outcome, _, notes) in
            start_holding_host_ports("relabel-stopped", definition, "", false).await
        {
            assert_eq!(outcome.unwrap().outcome, Outcome::Started, "{source}");
            assert!(names_it(&notes), "{source}: {notes:?}");
        }
        // One that runs already.
        let source = folder("relabel-running", "alpha", definition);
        let planned = plan(&source, &no_env).unwrap();
        let backend = FakeBackend::default();
        backend
            .containers
            .lock()
            .unwrap()
            .push(crate::ContainerSummary {
                id: "c1".into(),
                labels: HashMap::from([
                    (NAME_LABEL.to_string(), planned.name.clone()),
                    (SOURCE_LABEL.to_string(), planned.source.clone()),
                ]),
                state: "running".into(),
            });
        let notes = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| {
            if let Phase::NotApplied(text) = p {
                notes.lock().unwrap().push(text);
            }
        };
        let up = up_with(&backend, planned, &progress).await.unwrap();
        assert_eq!(up.outcome, Outcome::Running);
        let notes = notes.into_inner().unwrap();
        assert!(names_it(&notes), "{notes:?}");
    }

    // Verifies: OPS-claude-data-kept-per-workspace
    #[tokio::test]
    async fn a_data_folder_the_setting_moved_is_named_at_each_start_from_every_source() {
        // The container keeps the folder of its label, and a start that asks for nothing names
        // the folder the setting gives now, from each source.
        let elsewhere = std::env::temp_dir().join("brood-ws-elsewhere/alpha");
        let held = (
            crate::labels::CLAUDE_DATA_LABEL,
            elsewhere.to_str().unwrap(),
        );
        for (source, _, outcome, _, notes) in start_holding("data-moved", IMAGE, held, false).await
        {
            assert_eq!(outcome.unwrap().outcome, Outcome::Started, "{source}");
            let named = notes.iter().any(|n| {
                n.contains("of Claude Code's data") && n.contains(elsewhere.to_str().unwrap())
            });
            assert!(named, "{source}: {notes:?}");
        }
    }

    // Verifies: SEC-selinux-off-and-no-relabel
    #[tokio::test]
    async fn a_features_relabel_brood_cannot_read_is_refused_before_the_container_is_created() {
        let hex = "ef".repeat(32);
        for (mount, part) in [
            ("type=volume,source=c,target=/c,relabel=no", "'relabel=no'"),
            ("type=tmpfs,target=/c,z", "not to a tmpfs"),
            ("type=volume,source=c,target=/c,z,Z", "'z' and 'Z'"),
        ] {
            let source = folder(
                "relabel-feature",
                "alpha",
                r#"{ "image": "debian",
                     "features": { "ghcr.io/devcontainers/features/github-cli:1": {} } }"#,
            );
            let backend = FakeBackend {
                log: format!("sha256:{hex}\n"),
                ..Default::default()
            };
            backend.files.lock().unwrap().insert(
                format!("/features/{hex}/devcontainer-feature.json"),
                archive(
                    "devcontainer-feature.json",
                    &format!(r#"{{ "id": "gh", "mounts": [ "{mount}" ] }}"#),
                ),
            );
            let error = up(&backend, plan(&source, &no_env).unwrap())
                .await
                .err()
                .unwrap_or_else(|| panic!("{mount}: started"))
                .to_string();
            assert!(
                error.contains(part) && error.contains("github-cli"),
                "{mount}: {error}"
            );
            let created = backend.created.lock().unwrap();
            assert!(
                created.iter().all(|c| !c.labels.contains_key(NAME_LABEL)),
                "{mount}: the Workspace's container was created"
            );
        }
    }

    /// A Workspace named `alpha` of `source` in `state`.
    fn existing(source: &Path, state: &str) -> Workspace {
        Workspace {
            name: "alpha".into(),
            source: source.display().to_string(),
            state: state.into(),
            container: "c1".into(),
            display: false,
            logins: None,
            git: None,
            claude_data: None,
            again: Default::default(),
        }
    }

    #[test]
    fn a_git_urls_host_command_is_refused_where_it_would_run_and_skipped_where_it_runs_already() {
        // Verifies: SEC-lifecycle-and-host-commands G-11
        let source = folder(
            "decide-host",
            "alpha",
            r#"{ "image": "debian", "initializeCommand": "echo host" }"#,
        );
        let mut from_url = plan(&source, &no_env).unwrap();
        from_url.kind = SourceKind::HostClone(source.clone());
        for refused in [
            None,
            Some(existing(&source, "exited")),
            Some(existing(&source, "created")),
        ] {
            let error = decide(&from_url, refused.as_ref()).unwrap_err();
            let CoreError::HostCommand { command, .. } = &error else {
                panic!("{error}");
            };
            assert_eq!(command, r#""echo host""#);
            // The command may hold the value of a variable, so the message does not name it.
            assert!(!error.to_string().contains("echo host"), "{error}");
        }
        let running = decide(&from_url, Some(&existing(&source, "running"))).unwrap();
        assert_eq!(running.step, Step::Running("c1".into()));
        assert_eq!(running.host_command, None);

        // Allowed by its text, that command runs, and no other.
        for (named, runs) in [(r#""echo host""#, true), (r#""echo other""#, false)] {
            from_url.request.host_command = Some(named.into());
            assert_eq!(decide(&from_url, None).is_ok(), runs, "{named}");
        }
        from_url.request.allow_host_command = true;
        let asked = decide(&from_url, Some(&existing(&source, "exited"))).unwrap();
        assert_eq!(asked.step, Step::Start("c1".into()));
        assert!(asked.host_command.is_some());

        let local = decide(&plan(&source, &no_env).unwrap(), None).unwrap();
        assert_eq!(local.step, Step::Create);
        assert!(local.host_command.is_some());
    }

    #[test]
    fn a_name_another_source_holds_and_a_paused_workspace_are_refused_before_the_engine() {
        let source = folder("decide-name", "alpha", IMAGE);
        let planned = plan(&source, &no_env).unwrap();
        let error = decide(
            &planned,
            Some(&existing(Path::new("/elsewhere/alpha"), "running")),
        )
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("already exists, from /elsewhere/alpha"),
            "{error}"
        );
        let error = decide(&planned, Some(&existing(&source, "paused")))
            .unwrap_err()
            .to_string();
        assert!(error.contains("is paused"), "{error}");
    }

    #[test]
    fn the_create_commands_run_until_the_marker_and_the_start_command_at_each_start() {
        // Verifies: SEC-lifecycle-and-host-commands G-11
        let source = folder(
            "decide-commands",
            "alpha",
            r#"{ "image": "debian", "onCreateCommand": "a", "postCreateCommand": "b",
                 "postStartCommand": "c" }"#,
        );
        let lifecycle = plan(&source, &no_env).unwrap().definition.lifecycle;
        let names = |(create, start): (NamedCommands, NamedCommands)| {
            let names = |l: NamedCommands| l.into_iter().map(|(p, _)| p).collect::<Vec<_>>();
            (names(create), names(start))
        };
        let both = (
            vec![
                "onCreateCommand".to_string(),
                "postCreateCommand".to_string(),
            ],
            vec!["postStartCommand".to_string()],
        );
        let only_start = (Vec::new(), vec!["postStartCommand".to_string()]);
        let nothing = (Vec::<String>::new(), Vec::<String>::new());
        assert_eq!(names(commands(&lifecycle, Outcome::Created, false)), both);
        assert_eq!(names(commands(&lifecycle, Outcome::Started, false)), both);
        assert_eq!(
            names(commands(&lifecycle, Outcome::Started, true)),
            only_start
        );
        assert_eq!(names(commands(&lifecycle, Outcome::Running, false)), both);
        assert_eq!(names(commands(&lifecycle, Outcome::Running, true)), nothing);
    }

    #[test]
    fn a_definitions_mount_takes_the_place_of_a_features_at_the_same_target() {
        let mount = |source: &str, target: &str| crate::Mount {
            kind: crate::MountKind::Volume,
            source: Some(source.into()),
            target: target.into(),
            read_only: false,
            subpath: None,
            tmpfs: Default::default(),
        };
        let mut mounts = vec![mount("mine", "/cache/")];
        let named = merge_mounts(
            &mut mounts,
            vec![mount("theirs", "/cache"), mount("extra", "/extra")],
        );
        let sources: Vec<_> = mounts.iter().map(|m| m.source.clone().unwrap()).collect();
        assert_eq!(sources, ["mine", "extra"]);
        assert_eq!(named.len(), 1);
        assert!(named[0].contains("/cache"), "{named:?}");
    }

    #[test]
    fn a_features_mount_spelled_with_a_dot_or_a_doubled_slash_merges_with_the_definitions() {
        // Verifies: API-definition-subset-grown-by-adrs
        let mount = |source: &str, target: &str| crate::Mount {
            kind: crate::MountKind::Volume,
            source: Some(source.into()),
            target: target.into(),
            read_only: false,
            subpath: None,
            tmpfs: Default::default(),
        };
        for spelled in ["/x/./y", "/x//y"] {
            let mut mounts = vec![mount("mine", "/x/y")];
            let named = merge_mounts(&mut mounts, vec![mount("theirs", spelled)]);
            let sources: Vec<_> = mounts.iter().map(|m| m.source.clone().unwrap()).collect();
            assert_eq!(sources, ["mine"], "{spelled}");
            assert_eq!(named.len(), 1, "{spelled}");
        }
    }

    #[tokio::test]
    async fn up_names_what_it_does_not_act_on_and_the_cpus_the_engine_lacks() {
        //! Verifies: API-host-requirements-checked-not-enforced G-12
        let source = folder(
            "not-acted-on",
            "alpha",
            r#"{ "image": "debian", "shutdownAction": "stopContainer",
                 "hostRequirements": { "cpus": 8, "memory": "8gb", "storage": "1tb" } }"#,
        );
        let backend = FakeBackend {
            capacity: crate::Capacity {
                cpus: 4,
                memory: 16 << 30,
            },
            ..Default::default()
        };
        let notes = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| {
            if let Phase::NotApplied(text) | Phase::HostRequirements(text) = p {
                notes.lock().unwrap().push(text);
            }
        };
        let up = up_with(&backend, plan(&source, &no_env).unwrap(), &progress)
            .await
            .unwrap();
        assert_eq!(up.outcome, Outcome::Created);
        let notes = notes.lock().unwrap();
        // The storage is named as not acted on; the CPUs fall short and the memory does not.
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert!(notes[0].starts_with("shutdownAction"), "{notes:?}");
        assert!(
            notes[1].starts_with("hostRequirements.storage"),
            "{notes:?}"
        );
        assert_eq!(
            notes[2],
            "hostRequirements asks for 8 CPUs, and the engine offers 4"
        );
    }

    #[tokio::test]
    async fn a_shortfall_of_memory_is_named_in_gib_and_an_engine_without_an_answer_is_not_checked()
    {
        //! Verifies: API-host-requirements-checked-not-enforced G-12
        let source = folder(
            "memory-short",
            "alpha",
            r#"{ "image": "debian", "hostRequirements": { "cpus": 2, "memory": "8gb" } }"#,
        );
        let definition = plan(&source, &no_env).unwrap().definition;
        let small = FakeBackend {
            capacity: crate::Capacity {
                cpus: 8,
                memory: (7 << 30) + (1 << 29),
            },
            ..Default::default()
        };
        assert_eq!(
            host_shortfalls(&small, &definition).await,
            ["hostRequirements asks for 8.0 GiB of memory, and the engine offers 7.5 GiB"]
        );
        // An engine that reports neither its CPUs nor its memory is not checked.
        assert!(
            host_shortfalls(&FakeBackend::default(), &definition)
                .await
                .is_empty()
        );
    }

    // Verifies: SEC-host-display-only-where-asked G-28
    #[test]
    fn the_display_is_asked_by_flag_or_a_local_definition_and_given_with_its_label() {
        let source = folder(
            "display",
            "alpha",
            r#"{ "image": "debian", "customizations": { "brood": { "display": true } } }"#,
        );
        let mut planned = plan(&source, &no_env).unwrap();
        assert!(crate::display::wanted(&planned));
        planned.kind = SourceKind::HostClone(source.clone());
        assert!(
            !crate::display::wanted(&planned),
            "a Git URL's Definition asks for nothing"
        );
        planned.request.display = true;
        assert!(crate::display::wanted(&planned));

        let display = crate::display::Display {
            mounts: vec![crate::Mount {
                kind: crate::MountKind::Bind,
                source: Some("/run/user/1000/wayland-0".into()),
                target: crate::display::WAYLAND_TARGET.into(),
                read_only: false,
                subpath: None,
                tmpfs: Default::default(),
            }],
            env: vec![format!(
                "WAYLAND_DISPLAY={}",
                crate::display::WAYLAND_TARGET
            )],
            devices: vec!["/dev/dri/renderD128".into()],
            groups: vec![105],
            notes: Vec::new(),
        };
        let mut given = spec(&planned);
        crate::display::give(&mut given, &display, false);
        assert_eq!(given.labels[crate::labels::DISPLAY_LABEL], "1");
        assert!(given.mounts.contains(&display.mounts[0]));
        assert!(given.env.contains(&display.env[0]));
        assert_eq!(
            (given.devices.clone(), given.group_add.clone()),
            (display.devices.clone(), vec!["105".to_string()])
        );
        let mut rootless = spec(&planned);
        crate::display::give(&mut rootless, &display, true);
        assert_eq!(rootless.group_add, ["keep-groups"]);
    }

    fn a_display() -> Result<crate::display::Display, String> {
        Ok(crate::display::Display {
            mounts: Vec::new(),
            env: vec!["DISPLAY=:0".into()],
            devices: vec!["/dev/dri/renderD128".into()],
            groups: vec![105],
            notes: vec!["a note of the display".into()],
        })
    }

    fn no_display() -> Result<crate::display::Display, String> {
        Err("the host has neither a Wayland socket nor a local X11 display to give".into())
    }

    // Verifies: SEC-host-display-only-where-asked G-28
    #[tokio::test]
    async fn a_new_container_asked_for_the_display_is_created_with_it_and_a_definitions_ask_never_fails()
     {
        let source = folder("display-create", "alpha", IMAGE);
        let mut planned = plan(&source, &no_env).unwrap();
        planned.request.display = true;
        planned.display_reader = crate::display::Reader::Given(a_display());
        let backend = FakeBackend::default();
        up_with(&backend, planned, &|_| {}).await.unwrap();
        let created = backend.created.lock().unwrap()[0].clone();
        assert_eq!(created.labels[crate::labels::DISPLAY_LABEL], "1");
        assert!(created.env.contains(&"DISPLAY=:0".to_string()));
        assert_eq!(created.devices, ["/dev/dri/renderD128"]);
        assert_eq!(created.group_add, ["105"]);

        // A definition's ask on a host without a display is named, and the Workspace starts.
        let asking = folder(
            "display-headless",
            "beta",
            r#"{ "image": "debian", "customizations": { "brood": { "display": true } } }"#,
        );
        let mut planned = plan(&asking, &no_env).unwrap();
        planned.display_reader = crate::display::Reader::Given(no_display());
        let backend = FakeBackend::default();
        let notes = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| {
            if let Phase::NotApplied(text) = p {
                notes.lock().unwrap().push(text);
            }
        };
        let up = up_with(&backend, planned.clone(), &progress).await.unwrap();
        assert_eq!(up.outcome, Outcome::Created);
        assert!(
            notes
                .lock()
                .unwrap()
                .iter()
                .any(|n| n.contains("cannot give")),
            "{:?}",
            notes.lock().unwrap()
        );
        // The user's own ask on such a host refuses the start.
        planned.request.display = true;
        let error = up_with(&FakeBackend::default(), planned, &|_| {})
            .await
            .unwrap_err();
        assert!(error.to_string().contains("neither"), "{error}");
    }

    // Verifies: SEC-home-via-workspace-and-logins SEC-host-display-only-where-asked
    #[tokio::test]
    async fn broods_own_mounts_of_the_home_pass_beside_the_workspace_folder() {
        let source = folder("own-mounts", "alpha", IMAGE);
        on_github(&source);
        let mut planned = plan(&source, &no_env).unwrap();
        assert_eq!(planned.choice, Logins::HOST);
        planned.request.display = true;
        planned.display_reader = crate::display::Reader::Given(a_display());
        let backend = FakeBackend::default();
        up_with(&backend, planned, &|_| {}).await.unwrap();
        let created = backend.created.lock().unwrap()[0].clone();
        let home = PathBuf::from(no_env("HOME").unwrap());
        let from_home: Vec<PathBuf> = created
            .mounts
            .iter()
            .filter_map(|m| crate::host_path(m).map(Path::to_path_buf))
            .filter(|p| p.starts_with(&home))
            .collect();
        // The login folders of both programs, and the display's cookie where it has one.
        assert!(from_home.contains(&home.join(".claude")), "{from_home:?}");
        assert!(
            from_home.contains(&home.join(".config/gh/hosts.yml")),
            "{from_home:?}"
        );
        // And nothing of git's configuration, which lies in a volume (SEC-git-config-in-a-volume
        // §9).
        let git = home.join(".config/brood/git");
        assert!(
            !from_home.iter().any(|p| p.starts_with(&git)),
            "{from_home:?}"
        );
        // And each top-level entry of Claude Code's folder, read-only over it
        // (OPS-claude-data-kept-per-workspace §6).
        let own = |p: &PathBuf| {
            [
                home.join(".claude"),
                home.join(".config/gh/hosts.yml"),
                git.clone(),
            ]
            .contains(p)
                || p.parent() == Some(&home.join(".claude"))
                || crate::display::state_dir(&no_env).is_some_and(|s| p.starts_with(s))
        };
        assert!(from_home.iter().all(own), "{from_home:?}");
    }

    // Verifies: SEC-host-ports-allowed-per-start SEC-host-display-only-where-asked
    #[tokio::test]
    async fn a_label_of_the_image_speaks_for_no_choice_of_the_user() {
        let source = folder("labels-of-image", "alpha", IMAGE);
        let backend = FakeBackend::default();
        let labels = [
            (NAME_LABEL, "other"),
            (HOST_PORTS_LABEL, "5432"),
            (crate::labels::DISPLAY_LABEL, "1"),
            (crate::labels::FEATURES_LABEL, "[]"),
            ("maintainer", "me"),
        ];
        let image = crate::ImageInfo {
            labels: labels.map(|(k, v)| (k.into(), v.into())).into(),
            ..Default::default()
        };
        let images = &backend.images;
        images
            .lock()
            .unwrap()
            .insert("debian:bookworm-slim".into(), image);
        up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        // The container of the Workspace comes after the one its image is made in.
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(created.labels[NAME_LABEL], "alpha");
        assert_eq!(created.labels[HOST_PORTS_LABEL], "");
        assert!(host_ports_of(&created.labels).is_empty());
        assert!(!crate::labels::Kept::listed(&created.labels).display);
        // What the image tells of itself stays as the image has it.
        for kept in [crate::labels::FEATURES_LABEL, "maintainer"] {
            assert!(!created.labels.contains_key(kept), "{kept}");
        }
    }

    // Verifies: OPS-one-collector-shown-per-signal G-42
    #[tokio::test]
    async fn a_new_container_gets_the_telemetrys_variables_but_those_its_definition_sets() {
        let source = folder(
            "telemetry",
            "alpha",
            r#"{ "image": "debian", "containerEnv": { "OTEL_LOGS_EXPORTER": "console" } }"#,
        );
        let mut planned = plan(&source, &no_env).unwrap();
        planned.filled.telemetry = BTreeMap::from(
            [
                ("OTEL_LOGS_EXPORTER", "otlp"),
                ("OTEL_X", "1"),
                ("OTEL_OF_IMAGE", "1"),
            ]
            .map(|(k, v)| (k.into(), v.into())),
        );
        // What a Dockerfile or a Feature sets is in the image.
        let backend = FakeBackend::default();
        let image = crate::ImageInfo {
            env: vec!["OTEL_OF_IMAGE=own".into()],
            ..Default::default()
        };
        backend
            .images
            .lock()
            .unwrap()
            .insert("debian".into(), image);
        up(&backend, planned).await.unwrap();
        let created = backend.created.lock().unwrap()[0].clone();
        let named = |name: &str| {
            let of = |e: &&String| e.starts_with(name);
            created.env.iter().filter(of).cloned().collect::<Vec<_>>()
        };
        assert_eq!(named("OTEL_LOGS_EXPORTER"), ["OTEL_LOGS_EXPORTER=console"]);
        assert_eq!(named("OTEL_X"), ["OTEL_X=1"]);
        assert!(named("OTEL_OF_IMAGE").is_empty());
    }

    // Verifies: OPS-one-collector-shown-per-signal G-42
    #[tokio::test]
    async fn the_collectors_port_is_labelled_where_the_container_reaches_it_by_brood() {
        let created = async |case: &str, definition: &str, image_env: &[&str]| {
            let source = folder(case, "alpha", definition);
            let mut planned = plan(&source, &no_env).unwrap();
            planned.filled.telemetry = BTreeMap::from([(
                COLLECTOR_VARIABLE.to_string(),
                "http://localhost:4317".to_string(),
            )]);
            planned.filled.collector_port = Some(4317);
            let backend = FakeBackend::default();
            let image = crate::ImageInfo {
                env: image_env.iter().map(|e| e.to_string()).collect(),
                ..Default::default()
            };
            backend
                .images
                .lock()
                .unwrap()
                .insert("debian".into(), image);
            up(&backend, planned).await.unwrap();
            let created = backend.created.lock().unwrap()[0].clone();
            collector_port_of(&created.labels)
        };
        let plain = r#"{ "image": "debian" }"#;
        assert_eq!(created("collector", plain, &[]).await, Some(4317));
        // On the host's network, the container's `localhost` is the host's.
        let host = r#"{ "image": "debian", "runArgs": ["--network=host"] }"#;
        assert_eq!(created("collector-host", host, &[]).await, None);
        // Where the Definition names a collector itself, Brood holds no port for one it does not
        // use.
        let own = r#"{ "image": "debian",
                       "containerEnv": { "OTEL_EXPORTER_OTLP_ENDPOINT": "http://x:4318" } }"#;
        assert_eq!(created("collector-own", own, &[]).await, None);
        let in_image = ["OTEL_EXPORTER_OTLP_ENDPOINT=http://x:4318"];
        assert_eq!(created("collector-image", plain, &in_image).await, None);
    }

    // Verifies: SEC-host-display-only-where-asked G-28
    #[tokio::test]
    async fn a_rebuild_whose_new_container_gets_no_display_removes_the_old_cookie() {
        let source = folder("display-forgotten", "forgotten", IMAGE);
        let mut backend = FakeBackend::default();
        let request = Request::default();
        let start = super::start(
            || Ok(&backend),
            source.to_str().unwrap(),
            None,
            "1:1",
            &no_env,
            request,
            &|_| {},
        );
        let up = start.await.unwrap();
        // The engine answers the labels the container was created with: no display.
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert!(!created.labels.contains_key(crate::labels::DISPLAY_LABEL));
        backend.info.labels = created.labels;
        // A cookie of the Workspace, as a container with the display before it left.
        let state = crate::display::state_dir(&no_env).unwrap();
        let cookie = crate::display::cookie_file(&state, &up.name);
        std::fs::create_dir_all(cookie.parent().unwrap()).unwrap();
        std::fs::write(&cookie, "cookie").unwrap();

        let rebuild = crate::rebuild::rebuild(
            &backend,
            &up.name,
            "1:1",
            &no_env,
            Request::default(),
            false,
            &|_| {},
        );
        rebuild.await.unwrap();
        assert!(!cookie.exists(), "{} stays", cookie.display());
    }

    // Verifies: SEC-host-display-only-where-asked G-28
    #[tokio::test]
    async fn a_container_without_the_display_is_started_as_it_is_and_the_way_to_it_is_named() {
        let source = folder("display-hint", "alpha", IMAGE);
        let mut planned = plan(&source, &no_env).unwrap();
        planned.request.display = true;
        let backend = FakeBackend::default();
        backend
            .containers
            .lock()
            .unwrap()
            .push(crate::ContainerSummary {
                id: "c1".into(),
                labels: HashMap::from([
                    (NAME_LABEL.to_string(), "alpha".to_string()),
                    (SOURCE_LABEL.to_string(), planned.source.clone()),
                ]),
                state: "exited".into(),
            });
        let notes = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| {
            if let Phase::NotApplied(text) = p {
                notes.lock().unwrap().push(text);
            }
        };
        let up = up_with(&backend, planned, &progress).await.unwrap();
        assert_eq!(up.outcome, Outcome::Started);
        let notes = notes.lock().unwrap();
        assert!(
            notes
                .iter()
                .any(|n| n.contains("brood rm alpha") && n.contains("--display")),
            "{notes:?}"
        );
    }

    /// Starts an existing container whose label `brood.host-ports` holds `held`, once from each
    /// source whose Definition is `definition`: a local folder, a clone in the volume, and a clone
    /// in a host folder. A Git URL's start carries `allow_host_ports`. Each yields the source, the
    /// Workspace's name, the outcome, the engine's calls, and the notes of the start.
    async fn start_holding_host_ports(
        case: &str,
        definition: &str,
        held: &str,
        allow_host_ports: bool,
    ) -> Vec<(
        String,
        String,
        Result<Up, CoreError>,
        Vec<String>,
        Vec<String>,
    )> {
        start_holding(case, definition, (HOST_PORTS_LABEL, held), allow_host_ports).await
    }

    /// `start_holding_host_ports` for the label `label` holding `held`; `allow` gives a Git URL's
    /// start both `allow_host_ports` and `allow_exposure`.
    async fn start_holding(
        case: &str,
        definition: &str,
        (label, held): (&str, &str),
        allow: bool,
    ) -> Vec<(
        String,
        String,
        Result<Up, CoreError>,
        Vec<String>,
        Vec<String>,
    )> {
        let local = folder(case, "alpha", definition);
        let into = local.parent().unwrap().join("into");
        std::fs::create_dir_all(into.join("hello/.git")).unwrap();
        std::fs::write(into.join("hello/.devcontainer.json"), definition).unwrap();
        std::fs::write(
            into.join("hello/.git/config"),
            format!("[remote \"origin\"]\n\turl = {URL}\n"),
        )
        .unwrap();
        let local_source = local.to_str().unwrap();
        let mut results = Vec::new();
        for (source, mut backend, target) in [
            (local_source, FakeBackend::default(), None),
            (URL, volume_with(definition), None),
            (URL, FakeBackend::default(), Some(into.as_path())),
        ] {
            backend
                .info
                .labels
                .insert(label.to_string(), held.to_string());
            let request = Request {
                allow_host_ports: allow && source == URL,
                allow_exposure: allow && source == URL,
                ..Request::default()
            };
            let (_, planned) = plan_source(
                || Ok(&backend),
                source,
                target,
                "1000:1000",
                &no_env,
                request.into(),
                &|_| {},
            )
            .await
            .unwrap_or_else(|e| panic!("{source} into {target:?}: {e}"));
            let name = planned.name.clone();
            backend
                .containers
                .lock()
                .unwrap()
                .push(crate::ContainerSummary {
                    id: "c1".into(),
                    labels: HashMap::from([
                        (NAME_LABEL.to_string(), name.clone()),
                        (SOURCE_LABEL.to_string(), planned.source.clone()),
                    ]),
                    state: "exited".into(),
                });
            let notes = std::sync::Mutex::new(Vec::new());
            let progress = |p: Phase| {
                if let Phase::NotApplied(text) = p {
                    notes.lock().unwrap().push(text);
                }
            };
            let outcome = up_with(&backend, planned, &progress).await;
            let calls = backend.calls.lock().unwrap().clone();
            let notes = notes.into_inner().unwrap();
            results.push((
                format!("{source} into {target:?}"),
                name,
                outcome,
                calls,
                notes,
            ));
        }
        results
    }

    // Verifies: SEC-host-ports-allowed-per-start G-27
    #[tokio::test]
    async fn a_container_that_reaches_host_ports_its_start_no_longer_allows_is_refused_per_source()
    {
        // A container created when its Definition named 9222, which no Definition or request of
        // this start names (SEC-host-ports-allowed-per-start §4).
        for (source, name, outcome, calls, _) in
            start_holding_host_ports("host-ports-dropped", IMAGE, "9222", false).await
        {
            let error = outcome.err().unwrap_or_else(|| panic!("{source}: started"));
            // No permission lifts a port the Definition dropped, so the API names none.
            assert!(
                !matches!(&error, CoreError::HostPorts { .. }),
                "{source}: {error:?}"
            );
            let text = error.to_string();
            assert!(text.contains("9222"), "{source}: {text}");
            // Without its container a clone on the host is a local folder, so a new one comes by a
            // rebuild (SEC-host-access-asked-each-start §10).
            let (way, other) = (format!("brood rm {name}"), format!("brood rebuild {name}"));
            let on_host = source.starts_with(URL) && !source.ends_with("None");
            let (way, other) = if on_host { (other, way) } else { (way, other) };
            assert!(
                text.contains(&way) && !text.contains(&other),
                "{source}: {text}"
            );
            assert_eq!(
                text.contains("runs commands on it unasked"),
                on_host,
                "{text}"
            );
            assert!(
                !calls.contains(&"start c1".to_string()),
                "{source}: {calls:?}"
            );
        }
        // A Git URL's Definition names it, and the start lacks --allow-host-ports.
        let named =
            r#"{ "image": "debian", "customizations": { "brood": { "hostPorts": [9222] } } }"#;
        for (source, name, outcome, _, _) in
            start_holding_host_ports("host-ports-unallowed", named, "9222", false).await
        {
            if source.starts_with(URL) {
                let error = outcome.err().unwrap_or_else(|| panic!("{source}: started"));
                assert!(
                    error.to_string().contains("--allow-host-ports"),
                    "{source}: {error}"
                );
                // The way to create it anew takes the permission too, which a new container of
                // a Git URL needs (SEC-host-ports-allowed-per-start §4).
                let anew = match source.ends_with("None") {
                    true => "`brood up --allow-host-ports` create it anew".to_string(),
                    false => format!("`brood rebuild {name} --allow-host-ports` creates it anew"),
                };
                assert!(error.to_string().contains(&anew), "{source}: {error}");
                // The API names the ports, so that a permission starts it
                // (SEC-host-ports-allowed-per-start §4).
                assert!(
                    matches!(&error, CoreError::HostPorts { ports, .. } if ports == &[9222]),
                    "{source}: {error:?}"
                );
            } else {
                assert_eq!(outcome.unwrap().outcome, Outcome::Started, "{source}");
            }
        }
    }

    // Verifies: SEC-host-ports-allowed-per-start G-27
    #[tokio::test]
    async fn a_new_git_urls_container_with_host_ports_is_refused_before_it_is_made_unless_allowed()
    {
        let named = r#"{ "image": "debian",
            "customizations": { "brood": { "hostPorts": [9223, 9222] } } }"#;
        for allow in [false, true] {
            let backend = volume_with(named);
            let request = Request {
                allow_host_ports: allow,
                ..Request::default()
            };
            let up = start(|| Ok(&backend), URL, None, "1:1", &no_env, request, &|_| {}).await;
            let created = backend.created.lock().unwrap().clone();
            if allow {
                up.unwrap_or_else(|e| panic!("{e}"));
                let labels = &created.last().unwrap().labels;
                assert_eq!(port_set(host_ports_of(labels)), [9222, 9223]);
                continue;
            }
            let error = up.expect_err("started");
            let text = error.to_string();
            assert!(
                text.contains("9222, 9223") && text.contains("--allow-host-ports"),
                "{text}"
            );
            assert!(
                matches!(&error, CoreError::HostPorts { ports, .. } if ports == &[9222, 9223]),
                "{error:?}"
            );
            // The helpers that clone the URL come before its Definition is read.
            let made = created
                .iter()
                .filter(|c| !c.labels.contains_key(HELPER_LABEL));
            assert_eq!(made.count(), 0, "{created:?}");
            let calls = backend.calls.lock().unwrap().clone();
            assert!(
                calls.iter().all(|c| !c.starts_with("pull debian")),
                "{calls:?}"
            );
        }
    }

    // Verifies: SEC-host-ports-allowed-per-start G-27
    #[tokio::test]
    async fn host_ports_reordered_or_repeated_are_no_difference_per_source() {
        let named = r#"{ "image": "debian",
            "customizations": { "brood": { "hostPorts": [9223, 9222, 9222] } } }"#;
        for (source, _, outcome, _, notes) in
            start_holding_host_ports("host-ports-reordered", named, "9222,9223", true).await
        {
            let up = outcome.unwrap_or_else(|e| panic!("{source}: {e}"));
            assert_eq!(up.outcome, Outcome::Started, "{source}");
            assert!(
                !notes.iter().any(|n| n.contains("hostPorts")),
                "{source}: {notes:?}"
            );
        }
    }

    // Verifies: SEC-host-ports-allowed-per-start G-27
    #[test]
    fn a_local_folders_host_ports_are_recorded_and_a_git_urls_only_where_allowed() {
        let source = folder(
            "host-ports",
            "alpha",
            r#"{ "image": "debian", "customizations": { "brood": { "hostPorts": [9222] } } }"#,
        );
        let mut planned = plan(&source, &no_env).unwrap();
        assert_eq!(spec(&planned).labels[HOST_PORTS_LABEL], "9222");
        assert_eq!(host_ports_of(&spec(&planned).labels), [9222]);
        planned.kind = SourceKind::HostClone(source.clone());
        assert!(!spec(&planned).labels.contains_key(HOST_PORTS_LABEL));
        planned.request.allow_host_ports = true;
        assert_eq!(spec(&planned).labels[HOST_PORTS_LABEL], "9222");
    }

    // Verifies: API-daemon-exposes-app-ports G-26
    #[test]
    fn a_local_folders_exposure_is_recorded_and_a_git_urls_only_where_allowed() {
        let source = folder(
            "exposed",
            "alpha",
            r#"{ "image": "debian", "appPort": ["0.0.0.0:4320:4320", "[::]:8080:80", 3000] }"#,
        );
        let mut planned = plan(&source, &no_env).unwrap();
        let labels = spec(&planned).labels;
        assert_eq!(labels[EXPOSED_LABEL], "0.0.0.0:4320,[::]:8080");
        let read: Vec<String> = exposed_of(&labels)
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(read, ["0.0.0.0:4320", "[::]:8080"]);
        // The pairs stay as they were, the address left out.
        assert_eq!(labels[APP_PORTS_LABEL], "4320:4320,8080:80,3000:3000");
        planned.kind = SourceKind::HostClone(source.clone());
        assert!(!spec(&planned).labels.contains_key(EXPOSED_LABEL));
        planned.request.allow_exposure = true;
        assert_eq!(
            spec(&planned).labels[EXPOSED_LABEL],
            "0.0.0.0:4320,[::]:8080"
        );
    }

    // Verifies: API-daemon-exposes-app-ports G-26
    #[tokio::test]
    async fn a_git_urls_container_that_exposes_starts_only_by_its_permission() {
        let named = r#"{ "image": "debian", "appPort": "0.0.0.0:4320:4320" }"#;
        for allow in [false, true] {
            let held = (EXPOSED_LABEL, "0.0.0.0:4320");
            for (source, _, outcome, calls, notes) in
                start_holding("exposed-start", named, held, allow).await
            {
                if source.starts_with(URL) && !allow {
                    let error = outcome.err().unwrap_or_else(|| panic!("{source}: started"));
                    let text = error.to_string();
                    assert!(
                        text.contains("--allow-exposure") && text.contains("0.0.0.0:4320"),
                        "{source}: {text}"
                    );
                    assert!(!calls.contains(&"start c1".to_string()), "{calls:?}");
                } else {
                    let up = outcome.unwrap_or_else(|e| panic!("{source} {allow}: {e}"));
                    assert_eq!(up.outcome, Outcome::Started, "{source}");
                    assert!(!notes.iter().any(|n| n.contains("appPort")), "{notes:?}");
                }
            }
        }
        // A local folder whose Definition no longer exposes is told, and starts.
        for (source, _, outcome, _, notes) in start_holding(
            "exposed-dropped",
            IMAGE,
            (EXPOSED_LABEL, "0.0.0.0:4320"),
            true,
        )
        .await
        {
            assert_eq!(outcome.unwrap().outcome, Outcome::Started, "{source}");
            assert!(
                notes.iter().any(|n| n.contains("addresses of appPort")
                    && n.contains("exposes 0.0.0.0:4320, and this start none")),
                "{source}: {notes:?}"
            );
        }
    }

    // Verifies: API-daemon-exposes-app-ports SEC-host-access-asked-each-start G-26
    #[tokio::test]
    async fn a_git_urls_container_refused_for_its_exposure_is_told_the_local_way_only_on_the_host()
    {
        let named = r#"{ "image": "debian", "appPort": "0.0.0.0:4320:4320" }"#;
        let held = (EXPOSED_LABEL, "0.0.0.0:4320");
        for (source, _, outcome, _, _) in start_holding("exposed-local", named, held, false).await {
            if !source.starts_with(URL) {
                assert_eq!(outcome.unwrap().outcome, Outcome::Started, "{source}");
                continue;
            }
            let error = outcome.err().unwrap_or_else(|| panic!("{source}: started"));
            assert!(
                matches!(&error, CoreError::Exposure { .. }),
                "{source}: {error:?}"
            );
            let on_host = !source.ends_with("None");
            assert_eq!(
                error.to_string().contains("runs commands on it unasked"),
                on_host,
                "{source}: {error}"
            );
        }
    }

    /// The engine's calls of the helpers that clone `URL` into the volume and read its
    /// Definition, at each plan of it, the first of them `new<first>`; the helpers' image by the
    /// name `helper`.
    fn clone_calls(first: usize) -> Vec<String> {
        let id = |k: usize| format!("new{}", first + k);
        vec![
            "volume dc-projects".into(),
            "pull helper".into(),
            "create".into(),
            format!("remove {}", id(0)),
            "pull helper".into(),
            "create".into(),
            format!("start {}", id(1)),
            format!("wait {}", id(1)),
            format!("remove {}", id(1)),
            "pull helper".into(),
            "create".into(),
            format!("remove {}", id(2)),
            "pull helper".into(),
            "create".into(),
            format!("remove {}", id(3)),
        ]
    }

    /// The engine's calls, in order, of a new container of `definition` and of its rebuild once it
    /// runs, from each source: a local folder, a clone in the volume, and a clone in a host folder.
    async fn calls_of_a_creation_and_a_rebuild_per_source(
        case: &str,
        definition: &str,
    ) -> Vec<(&'static str, Vec<String>, Vec<String>, Vec<String>)> {
        let local = folder(case, "alpha", definition);
        let into = cloned_into(&format!("{case}-into"), definition);
        let local = local.to_str().unwrap();
        let mut results = Vec::new();
        for (kind, source, mut backend, target) in [
            ("a local folder", local, FakeBackend::default(), None),
            ("a clone in the volume", URL, volume_with(definition), None),
            (
                "a clone in a host folder",
                URL,
                FakeBackend::default(),
                Some(into.as_path()),
            ),
        ] {
            // Each source keeps Claude Code's data in a folder of its own, at the start and the
            // rebuild alike: two of them name their Workspace `hello`.
            let data = format!(
                "{}/{case}-{}",
                no_env("XDG_DATA_HOME").unwrap(),
                results.len()
            );
            let env = move |name: &str| match name {
                "XDG_DATA_HOME" => Some(data.clone()),
                name => no_env(name),
            };
            let request = Request::default();
            let up = super::start(
                || Ok(&backend),
                source,
                target,
                "1:1",
                &env,
                request,
                &|_| {},
            );
            let up = up.await.unwrap_or_else(|e| panic!("{kind}: {e}"));
            let created = std::mem::take(&mut *backend.calls.lock().unwrap());
            // The engine answers the labels the container was created with.
            let labels = backend
                .created
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .labels
                .clone();
            backend.info.labels = labels;
            let again = crate::rebuild::rebuild(
                &backend,
                &up.name,
                "1:1",
                &env,
                Request::default(),
                false,
                &|_| {},
            );
            again.await.unwrap_or_else(|e| panic!("{kind}: {e}"));
            let rebuilt = std::mem::take(&mut *backend.calls.lock().unwrap());
            // A rebuild that cannot write git's volume keeps the old container, which runs on.
            let labels = backend
                .created
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .labels
                .clone();
            backend.info.labels = labels;
            backend.pull_fails = Some((crate::git::HELPER_IMAGE.into(), "offline".into()));
            let again = crate::rebuild::rebuild(
                &backend,
                &up.name,
                "1:1",
                &env,
                Request::default(),
                false,
                &|_| {},
            );
            let error = again
                .await
                .err()
                .unwrap_or_else(|| panic!("{kind}: rebuilt"));
            assert!(error.to_string().contains("offline"), "{kind}: {error}");
            let failed = backend.calls.lock().unwrap().clone();
            results.push((kind, created, rebuilt, failed));
        }
        results
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-git-config-in-a-volume
    // OPS-claude-data-kept-per-workspace G-15
    #[tokio::test]
    async fn a_new_container_and_its_rebuild_call_the_engine_in_one_order_per_source() {
        // The helpers' image, which clones a Git URL and writes git's volume, by a short name.
        let short = |calls: Vec<String>| -> Vec<String> {
            let helper = crate::git::HELPER_IMAGE;
            calls
                .into_iter()
                .map(|c| c.replace(helper, "helper"))
                .collect()
        };
        let strings =
            |calls: &[&str]| -> Vec<String> { calls.iter().map(|c| c.to_string()).collect() };
        let with = |before: Vec<String>, after: &[&str]| [before, strings(after)].concat();
        for (kind, created, rebuilt, failed) in
            calls_of_a_creation_and_a_rebuild_per_source("creation-order", IMAGE).await
        {
            let (created, rebuilt, failed) = (short(created), short(rebuilt), short(failed));
            let (want_created, want_rebuilt, want_failed) = match kind {
                "a local folder" => (
                    strings(&[
                        "pull debian:bookworm-slim",
                        "volume brood-git-alpha",
                        "pull helper",
                        "write brood-git-alpha",
                        "create",
                        "start new0",
                    ]),
                    // The trial goes, then the old container, then git's volume is written for the
                    // new one (API-workspace-rebuilt-from-its-definition §4,
                    // SEC-git-config-in-a-volume §6).
                    strings(&[
                        "pull debian:bookworm-slim",
                        "volume brood-git-alpha",
                        "pull helper",
                        "create",
                        "remove new1",
                        "remove new0",
                        "write brood-git-alpha",
                        "create",
                        "start new2",
                    ]),
                    strings(&[
                        "pull debian:bookworm-slim",
                        "volume brood-git-alpha",
                        "pull helper",
                    ]),
                ),
                "a clone in the volume" => (
                    with(
                        clone_calls(0),
                        &[
                            "pull debian:bookworm-slim",
                            "volume brood-git-hello",
                            "pull helper",
                            "volume brood-claude-hello",
                            "write brood-git-hello",
                            "create",
                            "start new4",
                            "run new4",
                        ],
                    ),
                    // Its old container runs on until it goes: it writes no clone on the host.
                    with(
                        clone_calls(5),
                        &[
                            "pull debian:bookworm-slim",
                            "volume brood-git-hello",
                            "pull helper",
                            "volume brood-claude-hello",
                            "create",
                            "remove new9",
                            "remove new4",
                            "write brood-git-hello",
                            "create",
                            "start new10",
                            "run new10",
                        ],
                    ),
                    // The helper's image is the one that clones, so the plan fails first.
                    strings(&["volume dc-projects", "pull helper"]),
                ),
                _ => (
                    strings(&[
                        "pull debian:bookworm-slim",
                        "volume brood-git-hello",
                        "pull helper",
                        "volume brood-claude-hello",
                        "write brood-git-hello",
                        "create",
                        "start new0",
                        "run new0",
                    ]),
                    // The old container, which writes the clone on the host, holds still from
                    // before the volumes until it goes (SEC-host-access-asked-each-start §10).
                    strings(&[
                        "pull debian:bookworm-slim",
                        "pause new0",
                        "volume brood-git-hello",
                        "pull helper",
                        "volume brood-claude-hello",
                        "create",
                        "remove new1",
                        "remove new0",
                        "write brood-git-hello",
                        "create",
                        "start new2",
                        "run new2",
                    ]),
                    // The failed volumes resume it.
                    strings(&[
                        "pull debian:bookworm-slim",
                        "pause new2",
                        "volume brood-git-hello",
                        "pull helper",
                        "unpause new2",
                    ]),
                ),
            };
            assert_eq!(created, want_created, "{kind}: a new container");
            assert_eq!(rebuilt, want_rebuilt, "{kind}: a rebuild");
            assert_eq!(
                failed, want_failed,
                "{kind}: a rebuild that cannot write git's volume"
            );
        }
    }

    /// What a start says and the engine's calls, in order, of a new container of `definition`, of
    /// its start once it stopped, and of its start while it runs, from each source: a local folder,
    /// a clone in the volume, and a clone in a host folder, each with `request`; and a local folder
    /// of a root remote user under a rootful engine, with the host's logins.
    async fn says_and_calls_of_each_start_per_source(
        case: &str,
        definition: &str,
        request: Request,
    ) -> Vec<(&'static str, [(Vec<&'static str>, Vec<String>); 3])> {
        let local = folder(case, "alpha", definition);
        let into = cloned_into(&format!("{case}-into"), definition);
        let root = definition.replacen('{', r#"{ "remoteUser": "root","#, 1);
        let rooted = folder(&format!("{case}-root"), "rooted", &root);
        let (local, rooted) = (local.to_str().unwrap(), rooted.to_str().unwrap());
        let rootful = FakeBackend {
            rootful: true,
            ..FakeBackend::default()
        };
        let mut results = Vec::new();
        for (kind, source, mut backend, target) in [
            ("a local folder", local, FakeBackend::default(), None),
            ("a clone in the volume", URL, volume_with(definition), None),
            (
                "a clone in a host folder",
                URL,
                FakeBackend::default(),
                Some(into.as_path()),
            ),
            ("a root remote user", rooted, rootful, None),
        ] {
            // Each source keeps Claude Code's data in a folder of its own: two of them name their
            // Workspace `hello`. Its home holds a login of Claude Code and an entry Brood does not
            // know, which a Workspace with the login shares.
            let data = format!(
                "{}/{case}-{}",
                no_env("XDG_DATA_HOME").unwrap(),
                results.len()
            );
            let (home, _) = env_with_home(&format!("{case}-{}", results.len()));
            std::fs::create_dir_all(home.join(".claude")).unwrap();
            std::fs::write(home.join(".claude/.credentials.json"), "{}").unwrap();
            std::fs::write(home.join(".claude/notes"), "mine").unwrap();
            let home = home.display().to_string();
            let env = move |name: &str| match name {
                "XDG_DATA_HOME" => Some(data.clone()),
                "HOME" => Some(home.clone()),
                _ => None,
            };
            let request = match kind {
                "a root remote user" => Request {
                    logins: Some(Logins::HOST),
                    ..request.clone()
                },
                _ => request.clone(),
            };
            let mut starts = Vec::new();
            for state in [None, Some("exited"), Some("running")] {
                if let Some(state) = state {
                    // The engine answers the container as it was created, in `state`.
                    let created = backend.created.lock().unwrap().last().unwrap().clone();
                    backend.info.labels = created.labels.clone();
                    backend.info.binds = created
                        .mounts
                        .iter()
                        .filter(|m| m.kind == MountKind::Bind)
                        .map(|m| (m.source.clone().unwrap(), m.target.clone()))
                        .collect();
                    for container in backend.containers.lock().unwrap().iter_mut() {
                        container.state = state.into();
                    }
                }
                let said = std::sync::Mutex::new(Vec::new());
                let progress = |p: Phase| said.lock().unwrap().push(p.key());
                let request = request.clone();
                let up = super::start(
                    || Ok(&backend),
                    source,
                    target,
                    "1:1",
                    &env,
                    request,
                    &progress,
                );
                up.await.unwrap_or_else(|e| panic!("{kind} {state:?}: {e}"));
                let calls = std::mem::take(&mut *backend.calls.lock().unwrap());
                let calls = calls
                    .into_iter()
                    .map(|c| c.replace(crate::git::HELPER_IMAGE, "helper"))
                    .collect();
                starts.push((said.into_inner().unwrap(), calls));
            }
            let starts: [_; 3] = starts.try_into().unwrap();
            results.push((kind, starts));
        }
        results
    }

    // Verifies: ARC-start-removal-steps-shared OPS-claude-data-kept-per-workspace
    // SEC-git-config-in-a-volume SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn each_start_says_and_calls_the_engine_in_one_order_per_source() {
        let strings =
            |calls: &[&str]| -> Vec<String> { calls.iter().map(|c| c.to_string()).collect() };
        let with = |before: Vec<String>, after: &[&str]| [before, strings(after)].concat();
        for (kind, [new, stopped, running]) in
            says_and_calls_of_each_start_per_source("start-order", IMAGE, Request::default()).await
        {
            // What a start says of Claude Code's data comes after what it says of the logins, and
            // a new container's git volume is written before it is created.
            let (want_new, want_stopped, want_running) = match kind {
                "a local folder" => (
                    (
                        vec![
                            "logins-by-remote",
                            "claude-data",
                            "claude-data-shared",
                            "pulling",
                            "creating",
                            "starting",
                        ],
                        strings(&[
                            "pull debian:bookworm-slim",
                            "volume brood-git-alpha",
                            "pull helper",
                            "write brood-git-alpha",
                            "create",
                            "start new0",
                        ]),
                    ),
                    (
                        vec!["starting"],
                        strings(&["pull helper", "write brood-git-alpha", "start new0"]),
                    ),
                    (vec![], vec![]),
                ),
                "a clone in the volume" => (
                    (
                        vec![
                            "cloning",
                            "reading-definition",
                            "logins-withheld",
                            "claude-data",
                            "pulling",
                            "creating",
                            "starting",
                            "giving-clone",
                        ],
                        with(
                            clone_calls(0),
                            &[
                                "pull debian:bookworm-slim",
                                "volume brood-git-hello",
                                "pull helper",
                                "volume brood-claude-hello",
                                "write brood-git-hello",
                                "create",
                                "start new4",
                                "run new4",
                            ],
                        ),
                    ),
                    (
                        vec!["cloning", "reading-definition", "starting"],
                        with(
                            clone_calls(5),
                            &["pull helper", "write brood-git-hello", "start new4"],
                        ),
                    ),
                    (vec!["cloning", "reading-definition"], clone_calls(9)),
                ),
                "a clone in a host folder" => (
                    (
                        vec![
                            "cloning",
                            "logins-withheld",
                            "claude-data",
                            "pulling",
                            "creating",
                            "starting",
                        ],
                        strings(&[
                            "pull debian:bookworm-slim",
                            "volume brood-git-hello",
                            "pull helper",
                            "volume brood-claude-hello",
                            "write brood-git-hello",
                            "create",
                            "start new0",
                            "run new0",
                        ]),
                    ),
                    (
                        vec!["cloning", "starting"],
                        strings(&["pull helper", "write brood-git-hello", "start new0"]),
                    ),
                    (vec!["cloning"], vec![]),
                ),
                _ => (
                    // Root under a rootful engine gets no login of Claude Code, and its data lies
                    // in the volume; its starts name the logins it was asked for and lacks.
                    (
                        vec![
                            "claude-login-withheld",
                            "claude-data",
                            "pulling",
                            "creating",
                            "starting",
                            "logins-missing",
                        ],
                        strings(&[
                            "pull debian:bookworm-slim",
                            "volume brood-git-rooted",
                            "pull helper",
                            "volume brood-claude-rooted",
                            "write brood-git-rooted",
                            "create",
                            "start new0",
                        ]),
                    ),
                    (
                        vec!["not-applied", "starting", "logins-missing"],
                        strings(&["pull helper", "write brood-git-rooted", "start new0"]),
                    ),
                    (vec!["not-applied", "logins-missing"], vec![]),
                ),
            };
            assert_eq!(new, want_new, "{kind}: a new container");
            assert_eq!(stopped, want_stopped, "{kind}: a stopped container");
            assert_eq!(running, want_running, "{kind}: a running container");
        }
    }

    // Verifies: OPS-claude-data-kept-per-workspace ARC-start-removal-steps-shared
    #[tokio::test]
    async fn a_start_whose_claude_data_is_refused_says_first_what_the_definition_asks_unacted() {
        // A Definition with a property Brood does not act on, the host's network, and a folder
        // of Claude Code's data of its name that another source holds.
        let definition =
            r#"{ "image": "debian", "shutdownAction": "none", "runArgs": ["--network=host"] }"#;
        let case = "claude-data-refused-says";
        let source = folder(case, "alpha", definition);
        let (home, _) = env_with_home(case);
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::write(home.join(".claude/.credentials.json"), "{}").unwrap();
        let data = format!("{}/{case}", no_env("XDG_DATA_HOME").unwrap());
        let folders = PathBuf::from(&data).join("brood/claude");
        std::fs::create_dir_all(folders.join("alpha")).unwrap();
        std::fs::write(folders.join("alpha.brood-source"), "/elsewhere/alpha\n").unwrap();
        let home = home.display().to_string();
        let env = move |name: &str| match name {
            "XDG_DATA_HOME" => Some(data.clone()),
            "HOME" => Some(home.clone()),
            _ => None,
        };
        let backend = FakeBackend::default();
        let said = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| said.lock().unwrap().push(p.key());
        let up = super::start(
            || Ok(&backend),
            source.to_str().unwrap(),
            None,
            "1:1",
            &env,
            Request::default(),
            &progress,
        );
        let error = up.await.expect_err("started");
        assert!(error.to_string().contains("/elsewhere/alpha"), "{error}");
        assert_eq!(said.into_inner().unwrap(), ["not-applied", "host-network"]);
        assert!(backend.calls.lock().unwrap().is_empty());
    }

    // Verifies: OPS-claude-data-kept-per-workspace SEC-git-config-in-a-volume
    // SEC-host-display-only-where-asked SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn reconcile_returns_what_an_existing_container_keeps_per_source() {
        let case = "reconciled";
        let local = folder(case, "alpha", IMAGE);
        let into = cloned_into(&format!("{case}-into"), IMAGE);
        let local = local.to_str().unwrap();
        for (n, (kind, source, backend, target)) in [
            ("a local folder", local, FakeBackend::default(), None),
            ("a clone in the volume", URL, volume_with(IMAGE), None),
            (
                "a clone in a host folder",
                URL,
                FakeBackend::default(),
                Some(into.as_path()),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            // A home with a login of Claude Code and an entry Brood does not know, and a folder of
            // Claude Code's data of each source's own.
            let data = format!("{}/{case}-{n}", no_env("XDG_DATA_HOME").unwrap());
            let (home, _) = env_with_home(&format!("{case}-{n}"));
            std::fs::create_dir_all(home.join(".claude")).unwrap();
            std::fs::write(home.join(".claude/.credentials.json"), "{}").unwrap();
            std::fs::write(home.join(".claude/notes"), "mine").unwrap();
            let text = home.display().to_string();
            let env = move |name: &str| match name {
                "XDG_DATA_HOME" => Some(data.clone()),
                "HOME" => Some(text.clone()),
                _ => None,
            };
            let request = Request::default();
            let up = super::start(
                || Ok(&backend),
                source,
                target,
                "1:1",
                &env,
                request,
                &|_| {},
            );
            let up = up.await.unwrap_or_else(|e| panic!("{kind}: {e}"));
            // The container as it was created; planning again clones anew.
            let created = backend.created.lock().unwrap().last().unwrap().clone();
            let request = Request::default().into();
            let planned = plan_source(
                || Ok(&backend),
                source,
                target,
                "1:1",
                &env,
                request,
                &|_| {},
            );
            let (_, planned) = planned.await.unwrap_or_else(|e| panic!("{kind}: {e}"));
            let binds: Vec<(String, String)> = created
                .mounts
                .iter()
                .filter(|m| m.kind == MountKind::Bind)
                .map(|m| (m.source.clone().unwrap(), m.target.clone()))
                .collect();
            let mut backend = backend;
            backend.info.labels = created.labels.clone();
            backend.info.binds = binds.clone();
            let id = up.container.as_str();
            let said = std::sync::Mutex::new(Vec::new());
            let progress = |p: Phase| said.lock().unwrap().push(p.key());
            let stopped = Step::Start(id.into());
            let reconciled = reconcile(&backend, &planned, &stopped, id, &progress);
            let reconciled = reconciled.await.unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert!(said.lock().unwrap().is_empty(), "{kind}: {said:?}");
            // A local folder gets the login of Claude Code, and the binds of its data need the
            // host's folder, the own one, and the entries at its top; a Git URL's gets the
            // volume, which needs nothing of the host.
            let remade = (kind == "a local folder").then(|| {
                let host = planned.held.claude().unwrap().to_path_buf();
                let own = planned
                    .logins
                    .claude_data
                    .as_ref()
                    .unwrap()
                    .of(&planned.name);
                let at_top = binds
                    .iter()
                    .map(|(source, _)| PathBuf::from(source))
                    .filter(|source| source.parent() == Some(host.as_path()))
                    .collect::<Vec<_>>();
                assert!(at_top.contains(&host.join("notes")), "{at_top:?}");
                Remade { host, own, at_top }
            });
            let want = Reconciled {
                logins: Some(planned.choice.clone()),
                git: Some(planned.git()),
                git_bound: false,
                remade,
                display: false,
            };
            assert_eq!(reconciled, want, "{kind}: a stopped container");
            // A running one needs nothing made again.
            let running = Step::Running(id.into());
            let reconciled = reconcile(&backend, &planned, &running, id, &|_| {})
                .await
                .unwrap();
            let want = Reconciled {
                remade: None,
                ..want
            };
            assert_eq!(reconciled, want, "{kind}: a running container");
            // One from before the volume binds git's copy; one with the display keeps it; one
            // with another choice keeps its own.
            let copy = crate::git_config::host_copy(&env).unwrap();
            std::fs::create_dir_all(&copy).unwrap();
            backend
                .info
                .binds
                .push((copy.display().to_string(), "/brood/git/host".into()));
            let labels = &mut backend.info.labels;
            labels.insert(crate::labels::DISPLAY_LABEL.into(), "1".into());
            labels.insert(crate::labels::LOGINS_LABEL.into(), "none".into());
            labels.insert(crate::labels::GIT_LABEL.into(), "none".into());
            let reconciled = reconcile(&backend, &planned, &running, id, &|_| {}).await;
            let reconciled = reconciled.unwrap_or_else(|e| panic!("{kind}: {e}"));
            let want = Reconciled {
                logins: Some(Logins::NONE),
                git: Some(crate::git_config::Git::None),
                git_bound: true,
                display: true,
                ..want
            };
            assert_eq!(reconciled, want, "{kind}: a container of other choices");
        }
    }

    /// Starts a new container of `definition` once from each source: a local folder, a clone in
    /// the volume, and a clone in a host folder, each with `request`. Each yields the source, the
    /// outcome, the containers the engine created, and the phases of the start.
    async fn start_new_per_source(
        case: &str,
        definition: &str,
        request: Request,
    ) -> Vec<(
        &'static str,
        Result<Up, CoreError>,
        Vec<ContainerSpec>,
        Vec<(&'static str, String)>,
    )> {
        let local = folder(case, "alpha", definition);
        let into = cloned_into(&format!("{case}-into"), definition);
        let local = local.to_str().unwrap();
        let mut results = Vec::new();
        for (kind, source, backend, target) in [
            ("a local folder", local, FakeBackend::default(), None),
            ("a clone in the volume", URL, volume_with(definition), None),
            (
                "a clone in a host folder",
                URL,
                FakeBackend::default(),
                Some(into.as_path()),
            ),
        ] {
            let phases = std::sync::Mutex::new(Vec::new());
            let progress = |p: Phase| {
                let detail = p.detail().unwrap_or_default().to_string();
                phases.lock().unwrap().push((p.key(), detail));
            };
            let request = request.clone();
            let up = start(
                || Ok(&backend),
                source,
                target,
                "1:1",
                &no_env,
                request,
                &progress,
            );
            let up = up.await;
            let created = backend.created.lock().unwrap().clone();
            let created = created
                .into_iter()
                .filter(|c| !c.labels.contains_key(HELPER_LABEL))
                .collect();
            results.push((kind, up, created, phases.into_inner().unwrap()));
        }
        results
    }

    // Verifies: SEC-host-ports-allowed-per-start G-27
    #[tokio::test]
    async fn a_new_containers_host_ports_are_refused_per_source_unless_a_local_folder_or_allowed() {
        let named =
            r#"{ "image": "debian", "customizations": { "brood": { "hostPorts": [9222] } } }"#;
        for allow in [false, true] {
            let request = Request {
                allow_host_ports: allow,
                ..Request::default()
            };
            for (kind, up, created, _) in
                start_new_per_source(&format!("new-host-ports-{allow}"), named, request).await
            {
                let from_url = kind != "a local folder";
                if from_url && !allow {
                    let error = up.err().unwrap_or_else(|| panic!("{kind}: started"));
                    assert!(
                        matches!(&error, CoreError::HostPorts { ports, .. } if ports == &[9222]),
                        "{kind}: {error:?}"
                    );
                    assert!(created.is_empty(), "{kind}: {created:?}");
                } else {
                    up.unwrap_or_else(|e| panic!("{kind} {allow}: {e}"));
                    let labels = &created.last().unwrap().labels;
                    assert_eq!(labels[HOST_PORTS_LABEL], "9222", "{kind} {allow}");
                }
            }
        }
    }

    // Verifies: API-daemon-exposes-app-ports G-26
    #[tokio::test]
    async fn a_new_containers_exposure_is_held_back_per_source_unless_a_local_folder_or_allowed() {
        let named = r#"{ "image": "debian", "appPort": "0.0.0.0:4320:4320" }"#;
        for allow in [false, true] {
            let request = Request {
                allow_exposure: allow,
                ..Request::default()
            };
            for (kind, up, created, phases) in
                start_new_per_source(&format!("new-exposure-{allow}"), named, request).await
            {
                let from_url = kind != "a local folder";
                up.unwrap_or_else(|e| panic!("{kind} {allow}: {e}"));
                let labels = &created.last().unwrap().labels;
                let held = from_url && !allow;
                assert_eq!(
                    labels.get(EXPOSED_LABEL).map(String::as_str),
                    (!held).then_some("0.0.0.0:4320"),
                    "{kind} {allow}"
                );
                let told = phases
                    .iter()
                    .any(|(k, d)| *k == "not-applied" && d.contains("--allow-exposure"));
                assert_eq!(told, held, "{kind} {allow}: {phases:?}");
            }
        }
    }

    // Verifies: SEC-host-access-asked-each-start
    #[tokio::test]
    async fn a_new_containers_host_access_is_asked_per_source_unless_a_local_folder_or_allowed() {
        let reached = std::env::temp_dir().join(format!("brood-ws-reached-{}", std::process::id()));
        std::fs::create_dir_all(&reached).unwrap();
        let reached = std::fs::canonicalize(&reached).unwrap();
        let definition = format!(
            r#"{{ "image": "debian", "mounts": [ "source={},target=/r,type=bind" ] }}"#,
            reached.display()
        );
        for allow in [false, true] {
            let request = Request {
                allowed: Allowed {
                    paths: allow.then(|| reached.clone()).into_iter().collect(),
                    env: Vec::new(),
                },
                ..Request::default()
            };
            let case = format!("new-host-access-{allow}");
            for (kind, up, created, _) in start_new_per_source(&case, &definition, request).await {
                let from_url = kind != "a local folder";
                if from_url && !allow {
                    let Err(CoreError::HostAccess(asked)) = up else {
                        panic!("{kind}: {up:?}");
                    };
                    assert!(asked.paths.contains_key(&reached), "{kind}: {asked:?}");
                    assert!(created.is_empty(), "{kind}: {created:?}");
                } else {
                    up.unwrap_or_else(|e| panic!("{kind} {allow}: {e}"));
                    assert_eq!(created.len(), 1, "{kind} {allow}");
                }
            }
        }
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_new_containers_mount_of_the_volume_of_clones_is_refused_per_source_but_a_local_folders()
     {
        let definition =
            r#"{ "image": "debian", "mounts": [ "source=dc-projects,target=/all,type=volume" ] }"#;
        for (kind, up, created, _) in
            start_new_per_source("new-volume-of-clones", definition, Request::default()).await
        {
            if kind == "a local folder" {
                up.unwrap_or_else(|e| panic!("{kind}: {e}"));
                assert_eq!(created.len(), 1, "{kind}");
            } else {
                let error = up.err().unwrap_or_else(|| panic!("{kind}: started"));
                assert!(
                    error.to_string().contains("other repositories' clones"),
                    "{kind}: {error}"
                );
                assert!(created.is_empty(), "{kind}: {created:?}");
            }
        }
    }

    #[test]
    fn a_link_on_the_way_to_a_url_clones_definition_or_lockfile_is_refused() {
        // Verifies: SEC-url-sources-read-within-clone
        let root = std::env::temp_dir().join(format!("brood-ws-into-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let other = root.join("other/.devcontainer");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("devcontainer.json"), IMAGE).unwrap();
        let clone = root.join("clone");
        std::fs::create_dir_all(&clone).unwrap();
        std::os::unix::fs::symlink("../other/.devcontainer", clone.join(".devcontainer")).unwrap();
        let error = refuse_links_to_definition(&clone).unwrap_err();
        assert!(error.to_string().contains("is a symbolic link"), "{error}");

        // A plain Definition passes, and a linked lockfile beside it is refused.
        std::fs::remove_file(clone.join(".devcontainer")).unwrap();
        std::fs::create_dir_all(clone.join(".devcontainer")).unwrap();
        std::fs::write(clone.join(".devcontainer/devcontainer.json"), IMAGE).unwrap();
        refuse_links_to_definition(&clone).unwrap();
        std::os::unix::fs::symlink(
            "/etc/hostname",
            clone.join(".devcontainer/devcontainer-lock.json"),
        )
        .unwrap();
        assert!(refuse_links_to_definition(&clone).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn up_creates_the_container_with_the_run_args_and_names_the_host_network() {
        // Verifies: API-run-args-named-or-refused G-10
        let source = folder(
            "run-args",
            "alpha",
            r#"{ "image": "debian", "runArgs": [
                 "--add-host=host.docker.internal:host-gateway", "--network=host",
                 "--pids-limit=8192", "--hostname=HiveVM", "--tmpfs",
                 "/tmp:rw,exec,nosuid,nodev,mode=1777" ] }"#,
        );
        let backend = FakeBackend::default();
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        up_with(&backend, plan(&source, &no_env).unwrap(), &progress)
            .await
            .unwrap();
        let created = backend.created.lock().unwrap();
        let run_args = &created[0].run_args;
        assert_eq!(run_args.add_hosts, ["host.docker.internal:host-gateway"]);
        assert!(run_args.host_network);
        assert_eq!(run_args.pids_limit, Some(8192));
        assert_eq!(run_args.hostname.as_deref(), Some("HiveVM"));
        assert_eq!(run_args.tmpfs["/tmp"], "rw,exec,nosuid,nodev,mode=1777");
        assert_eq!(phases.lock().unwrap()[0], "host-network");
    }

    #[tokio::test]
    async fn only_a_bind_under_a_rootful_engine_or_rootless_podman_takes_the_host_ids() {
        // Verifies: ARC-host-ids-for-remote-user
        let ids = Some(crate::ids::HostIds {
            uid: 1001,
            gid: 1001,
        });
        let image_of = |backend: &FakeBackend| {
            backend
                .created
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .image
                .clone()
        };
        let bound = folder(
            "ids-bind",
            "alpha",
            r#"{ "image": "debian", "remoteUser": "dev" }"#,
        );
        let mut planned = plan(&bound, &no_env).unwrap();
        planned.host_ids = ids;

        let rootful = FakeBackend {
            rootful: true,
            ..Default::default()
        };
        up(&rootful, planned.clone()).await.unwrap();
        assert!(image_of(&rootful).starts_with("brood-features:"));
        let script = rootful.runs.lock().unwrap()[0].0.last().unwrap().clone();
        assert!(script.contains("'dev' 1001 1001 ''"), "{script}");

        let created = rootful.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(created.userns, None);

        let rootless = FakeBackend::default();
        up(&rootless, planned.clone()).await.unwrap();
        assert_eq!(image_of(&rootless), "debian");

        // Rootless Podman keeps the host user's ID: the remote user takes it, and the container
        // runs in the user namespace `keep-id` (ARC-host-ids-for-remote-user).
        let podman = FakeBackend {
            keep_id: true,
            ..Default::default()
        };
        up(&podman, planned).await.unwrap();
        assert!(image_of(&podman).starts_with("brood-features:"));
        let created = podman.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(created.userns.as_deref(), Some("keep-id"));

        let in_volume = folder(
            "ids-volume",
            "alpha",
            r#"{ "image": "debian", "remoteUser": "dev",
                 "workspaceMount": "type=volume,source=code,target=/workspaces/alpha" }"#,
        );
        let mut planned = plan(&in_volume, &no_env).unwrap();
        planned.host_ids = ids;
        let backend = FakeBackend::default();
        up(&backend, planned).await.unwrap();
        assert_eq!(image_of(&backend), "debian");
    }

    #[tokio::test]
    async fn a_workspaces_name_gives_its_container_and_another_name_stays_a_container() {
        // Verifies: API-daemon-exposes-app-ports
        let backend = FakeBackend::with(&[
            ("abcdef0123456789", "alpha", "/src/alpha"),
            ("fedcba9876543210", "beta", "/src/beta"),
        ]);
        let file = folder("given", "state", "{}").join("brood").join("current");
        use_workspace(&backend, "alpha", &file).await.unwrap();

        // A Workspace's name gives its container, whichever Workspace is current.
        assert_eq!(
            resolve(&backend, Some("alpha"), &file).await.unwrap(),
            "abcdef0123456789"
        );
        assert_eq!(
            resolve(&backend, Some("beta"), &file).await.unwrap(),
            "fedcba9876543210"
        );
        // A name no Workspace carries stays a container's name or id, as given.
        assert_eq!(
            resolve(&backend, Some("some-container"), &file)
                .await
                .unwrap(),
            "some-container"
        );
        assert_eq!(
            resolve(&backend, Some("fedcba987654"), &file)
                .await
                .unwrap(),
            "fedcba987654"
        );
        // Given nothing, the current Workspace's container.
        assert_eq!(
            resolve(&backend, None, &file).await.unwrap(),
            "abcdef0123456789"
        );
    }

    #[tokio::test]
    async fn a_workspaces_name_is_taken_without_a_current_workspace() {
        // Verifies: ARC-record-labels-in-one-module
        let backend = FakeBackend::with(&[("1", "alpha", "/src/alpha")]);
        let file = folder("no-current", "state", "{}")
            .join("brood")
            .join("current");
        assert_eq!(resolve(&backend, Some("alpha"), &file).await.unwrap(), "1");
        let none = resolve(&backend, None, &file)
            .await
            .unwrap_err()
            .to_string();
        assert!(none.contains("brood use <name>"), "{none}");
    }

    #[tokio::test]
    async fn up_pulls_creates_and_starts_a_new_workspace() {
        let source = folder("up", "alpha", IMAGE);
        on_github(&source);
        let backend = FakeBackend::default();
        let up = up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        assert_eq!(up.name, "alpha");
        assert_eq!(up.folder, "/workspaces/alpha");
        assert_eq!(up.outcome, Outcome::Created);
        assert_eq!(
            *backend.calls.lock().unwrap(),
            // The run asks the remote user, to give `gh`'s folder to
            // (SEC-logins-host-or-none-chosen §3).
            // The volume of git's configuration is made and written before the container
            // (SEC-git-config-in-a-volume §5, §6).
            [
                "pull debian:bookworm-slim",
                "volume brood-git-alpha",
                &format!("pull {}", crate::git::HELPER_IMAGE),
                "write brood-git-alpha",
                "create",
                "start new0",
                "run new0"
            ]
        );
    }

    #[tokio::test]
    async fn up_again_on_the_same_source_creates_no_second_container() {
        let source = folder("again", "alpha", IMAGE);
        let backend = FakeBackend::default();
        up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        let again = up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        assert_eq!(again.outcome, Outcome::Running);
        assert_eq!(again.container, "new0");
        assert_eq!(backend.created.lock().unwrap().len(), 1);

        backend.containers.lock().unwrap()[0].state = "exited".into();
        let restarted = up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        assert_eq!(restarted.outcome, Outcome::Started);
        assert_eq!(backend.calls.lock().unwrap().last().unwrap(), "start new0");
        assert_eq!(backend.created.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_name_another_source_holds_is_refused_naming_it() {
        let source = folder("taken", "alpha", IMAGE);
        let backend = FakeBackend::with(&[("abcdef0123456789", "alpha", "/elsewhere/alpha")]);
        let error = up(&backend, plan(&source, &no_env).unwrap())
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("'alpha' already exists, from /elsewhere/alpha"),
            "{error}"
        );
        assert!(error.contains("abcdef012345"), "{error}");
        assert!(backend.calls.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_stopped_current_workspace_names_brood_up() {
        let backend = FakeBackend::with(&[("1", "alpha", "/src/alpha")]);
        backend.containers.lock().unwrap()[0].state = "exited".into();
        let file = folder("stopped", "state", "{}")
            .join("brood")
            .join("current");
        use_workspace(&backend, "alpha", &file).await.unwrap();
        let error = resolve(&backend, None, &file)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("'alpha' is exited; start it with `brood up /src/alpha`"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn ls_lists_the_labelled_containers_by_name() {
        let backend =
            FakeBackend::with(&[("2", "beta", "/src/beta"), ("1", "alpha", "/src/alpha")]);
        let names: Vec<String> = list(&backend)
            .await
            .unwrap()
            .into_iter()
            .map(|w| w.name)
            .collect();
        assert_eq!(names, ["alpha", "beta"]);
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-host-display-only-where-asked
    #[tokio::test]
    async fn the_list_names_a_display_to_a_new_start_only_where_the_container_says_its_source() {
        // A container of a brood before the label of the source, whose image may have set the
        // display's label, and one that says where its source came from, of a Git URL or not.
        for (from_url, again) in [(None, false), (Some("true"), true), (Some("false"), true)] {
            let backend = FakeBackend::with(&[("1", "alpha", "https://example.com/alpha.git")]);
            {
                let mut containers = backend.containers.lock().unwrap();
                let labels = &mut containers[0].labels;
                labels.insert(crate::labels::DISPLAY_LABEL.into(), "1".into());
                if let Some(from_url) = from_url {
                    labels.insert(FROM_URL_LABEL.into(), from_url.into());
                }
            }
            let listed = list(&backend).await.unwrap().remove(0);
            assert!(listed.display, "{from_url:?}");
            assert_eq!(listed.again.display, again, "{from_url:?}");
        }
    }

    #[tokio::test]
    async fn remove_takes_the_container_and_the_current_workspace_with_it() {
        //! Verifies: G-16
        let backend =
            FakeBackend::with(&[("1", "alpha", "/src/alpha"), ("2", "beta", "/src/beta")]);
        let file = folder("remove", "state", "{}")
            .join("brood")
            .join("current");
        use_workspace(&backend, "beta", &file).await.unwrap();

        // Another Workspace leaves the current one alone.
        let removed = remove(&backend, "alpha", &file, None).await.unwrap();
        assert_eq!(removed.container, "1");
        assert_eq!(resolve(&backend, None, &file).await.unwrap(), "2");
        assert!(
            backend
                .calls
                .lock()
                .unwrap()
                .contains(&"remove 1".to_string())
        );

        // The current one is current no more.
        remove(&backend, "beta", &file, None).await.unwrap();
        let none = resolve(&backend, None, &file)
            .await
            .unwrap_err()
            .to_string();
        assert!(none.contains("no current Workspace"), "{none}");
        assert!(list(&backend).await.unwrap().is_empty());

        // An unknown name is named, and nothing goes.
        let calls = backend.calls.lock().unwrap().len();
        let error = remove(&backend, "gamma", &file, None)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("'gamma'"), "{error}");
        assert_eq!(backend.calls.lock().unwrap().len(), calls);
    }

    // Verifies: API-workspace-stop-keeps-container G-14
    #[tokio::test]
    async fn stop_stops_a_running_workspace_alone_and_keeps_its_container() {
        let backend =
            FakeBackend::with(&[("1", "alpha", "/src/alpha"), ("2", "beta", "/src/beta")]);
        let alpha = find(&backend, "alpha").await.unwrap();
        assert!(stop(&backend, &alpha).await.unwrap());
        assert_eq!(*backend.calls.lock().unwrap(), ["stop 1"]);
        assert_eq!(list(&backend).await.unwrap().len(), 2);

        // One that stopped already is left alone.
        backend.containers.lock().unwrap()[0].state = "exited".into();
        let alpha = find(&backend, "alpha").await.unwrap();
        assert!(!stop(&backend, &alpha).await.unwrap());
        assert_eq!(*backend.calls.lock().unwrap(), ["stop 1"]);
    }

    #[tokio::test]
    async fn use_makes_a_workspace_current_and_resolve_finds_its_container() {
        let backend =
            FakeBackend::with(&[("1", "alpha", "/src/alpha"), ("2", "beta", "/src/beta")]);
        let file = folder("use", "state", "{}").join("brood").join("current");
        let none = resolve(&backend, None, &file)
            .await
            .unwrap_err()
            .to_string();
        assert!(none.contains("brood use <name>"), "{none}");

        use_workspace(&backend, "beta", &file).await.unwrap();
        assert_eq!(resolve(&backend, None, &file).await.unwrap(), "2");
        assert_eq!(
            resolve(&backend, Some("given"), &file).await.unwrap(),
            "given"
        );
        assert_eq!(resolve(&backend, Some("alpha"), &file).await.unwrap(), "1");
        assert!(use_workspace(&backend, "gamma", &file).await.is_err());

        let gone = FakeBackend::with(&[("1", "alpha", "/src/alpha")]);
        let error = resolve(&gone, None, &file).await.unwrap_err().to_string();
        assert!(
            error.contains("'beta' has no container any more"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn resolve_names_the_engine_error_where_the_engine_cannot_list() {
        let file = folder("resolve-engine", "state", "{}")
            .join("brood")
            .join("current");
        let backend = FakeBackend::with(&[("1", "alpha", "/src/alpha")]);
        use_workspace(&backend, "alpha", &file).await.unwrap();
        let failing = FakeBackend {
            list_fails: Some("cannot connect".into()),
            ..FakeBackend::with(&[("1", "alpha", "/src/alpha")])
        };
        let error = resolve(&failing, None, &file)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("the container engine failed: cannot connect"),
            "{error}"
        );
    }

    #[test]
    fn the_current_file_lies_under_xdg_state_home_or_home() {
        let some = |v: &str| Some(std::ffi::OsString::from(v));
        assert_eq!(
            current_file_in(some("/state"), some("/home/u")).unwrap(),
            PathBuf::from("/state/brood/current")
        );
        assert_eq!(
            current_file_in(some(""), some("/home/u")).unwrap(),
            PathBuf::from("/home/u/.local/state/brood/current")
        );
        assert!(current_file_in(None, None).is_err());
    }

    #[test]
    fn a_relative_home_or_state_home_names_no_current_file() {
        //! Verifies: SEC-home-via-workspace-and-logins
        let some = |v: &str| Some(std::ffi::OsString::from(v));
        for (state, home) in [
            (None, some("relative")),
            (some("state"), None),
            (some("state"), some("relative")),
            (some(""), some("")),
        ] {
            let error = current_file_in(state.clone(), home.clone()).unwrap_err();
            assert!(
                error.to_string().contains("HOME"),
                "{state:?} {home:?}: {error}"
            );
        }
        assert_eq!(
            current_file_in(some("state"), some("/home/u")).unwrap(),
            PathBuf::from("/home/u/.local/state/brood/current")
        );
    }

    #[test]
    fn environment_names_the_engine_or_the_server_cannot_carry_are_refused() {
        for (property, key) in [
            ("containerEnv", "A=B"),
            ("remoteEnv", "A=B"),
            ("remoteEnv", "A,B"),
            ("remoteEnv", "BROOD_UNSET"),
            ("remoteEnv", ""),
        ] {
            let text = format!(r#"{{ "image": "d", "{property}": {{ "{key}": null }} }}"#).replace(
                "null",
                if property == "containerEnv" {
                    "\"x\""
                } else {
                    "null"
                },
            );
            let source = folder("envname", "alpha", &text);
            let error = plan(&source, &no_env).unwrap_err().to_string();
            assert!(
                error.contains(&format!("{property}: '{key}'")),
                "{key}: {error}"
            );
        }
    }

    #[tokio::test]
    async fn a_paused_workspace_is_named_not_started() {
        let source = folder("paused", "alpha", IMAGE);
        let backend =
            FakeBackend::with(&[("abcdef", "alpha", source.display().to_string().as_str())]);
        backend.containers.lock().unwrap()[0].state = "paused".into();
        let error = up(&backend, plan(&source, &no_env).unwrap())
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("'alpha' is paused"), "{error}");
        assert!(backend.calls.lock().unwrap().is_empty());
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn the_folders_the_engine_makes_for_ghs_login_go_to_the_remote_user() {
        let (home, env) = env_with_home("gh-owner");
        let chowns = |backend: &FakeBackend| -> Vec<Vec<String>> {
            let runs = backend.runs.lock().unwrap();
            let as_root = runs
                .iter()
                .filter(|(_, user, _)| user.as_deref() == Some("0"));
            as_root
                .map(|(command, _, _)| command.clone())
                .filter(|command| command[0] == "chown")
                .collect()
        };
        // At Brood's place, which the image lacks, both folders are made by the engine.
        let source = folder(
            "gh-owner",
            "alpha",
            r#"{ "image": "debian", "remoteUser": "vscode" }"#,
        );
        on_github(&source);
        let backend = FakeBackend::default();
        up(&backend, plan(&source, &env).unwrap()).await.unwrap();
        assert_eq!(
            chowns(&backend),
            [["chown", "-h", "vscode:", "/brood", "/brood/gh"]]
        );
        // The stat went to a container of the image alone, which mounts nothing and is no
        // Workspace's: the engine's stat of the real one would make its targets first.
        let probes = backend.probes.lock().unwrap().clone();
        assert_eq!(probes.len(), 1);
        assert!(probes[0].mounts.is_empty() && !probes[0].labels.contains_key(NAME_LABEL));
        assert_eq!(*backend.probes_removed.lock().unwrap(), ["probe0"]);
        // An engine without the stat refuses the start before the create, and the probe goes.
        let backend = FakeBackend {
            stat_fails: true,
            ..FakeBackend::default()
        };
        up(&backend, plan(&source, &env).unwrap())
            .await
            .unwrap_err();
        let made = backend.created.lock().unwrap().clone();
        assert!(
            made.iter().all(|c| !c.labels.contains_key(NAME_LABEL)),
            "{made:?}"
        );
        assert_eq!(*backend.probes_removed.lock().unwrap(), ["probe0"]);
        // At the place the definition names, only what the image lacks; never `hosts.yml`.
        let named = r#"{ "image": "debian", "remoteUser": "vscode",
            "containerEnv": { "GH_CONFIG_DIR": "/home/vscode/.config/gh" } }"#;
        let source = folder("gh-owner-named", "alpha", named);
        on_github(&source);
        let backend = FakeBackend::default();
        for there in ["/home", "/home/vscode", "/home/vscode/.config"] {
            backend
                .files
                .lock()
                .unwrap()
                .insert(there.into(), archive("d", "x"));
        }
        up(&backend, plan(&source, &env).unwrap()).await.unwrap();
        assert_eq!(
            chowns(&backend),
            [["chown", "-h", "vscode:", "/home/vscode/.config/gh"]]
        );
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert!(
            created
                .mounts
                .iter()
                .any(|m| m.target == "/home/vscode/.config/gh/hosts.yml"),
            "{:?}",
            created.mounts
        );
        // Without `gh`'s login, nothing of it: no mount, no variable, no file, no owner.
        let _ = std::fs::remove_dir_all(home.join(".config"));
        let source = folder(
            "gh-owner-none",
            "alpha",
            r#"{ "image": "debian", "remoteUser": "vscode" }"#,
        );
        let backend = FakeBackend::default();
        let mut planned = plan(&source, &env).unwrap();
        planned.choice = Logins::parse("host:claude").unwrap();
        let request = Request {
            logins: Some(planned.choice.clone()),
            ..Request::default()
        };
        let planned = plan_folder(
            &source,
            &env,
            SourceKind::Folder,
            request.into(),
            (planned.choice, Trust::Unasked),
        )
        .unwrap();
        up(&backend, planned).await.unwrap();
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert!(
            created
                .mounts
                .iter()
                .all(|m| !m.target.starts_with("/brood/gh"))
        );
        assert!(created.env.iter().all(|e| !e.starts_with("GH_CONFIG_DIR=")));
        assert!(!home.join(".config/gh").exists());
        assert!(chowns(&backend).is_empty());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[tokio::test]
    async fn up_shares_the_hosts_logins_and_makes_their_missing_folders() {
        let source = folder("logins", "alpha", IMAGE);
        on_github(&source);
        let home = source.parent().unwrap().join("home");
        let home_str = home.display().to_string();
        let env = move |name: &str| (name == "HOME").then(|| home_str.clone());
        let backend = FakeBackend::default();
        let planned = plan(&source, &env).unwrap();
        // Nothing is made before the engine is reached.
        assert!(!home.exists());
        up(&backend, planned).await.unwrap();
        assert!(home.join(".claude").is_dir() && home.join(".config/gh").is_dir());
        // `gh`'s login is its `hosts.yml` alone, made empty for the user alone, in a folder for
        // the user alone (SEC-logins-host-or-none-chosen §3).
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: PathBuf| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            let hosts = home.join(".config/gh/hosts.yml");
            assert_eq!(std::fs::read(&hosts).unwrap(), b"");
            assert_eq!(mode(hosts), 0o600);
            assert_eq!(mode(home.join(".config/gh")), 0o700);
        }
        let created = backend.created.lock().unwrap()[0].clone();
        // The mounts of Claude Code's data over its folder have tests of their own
        // (OPS-claude-data-kept-per-workspace).
        let targets: Vec<&str> = created
            .mounts
            .iter()
            .map(|m| m.target.as_str())
            .filter(|t| !t.starts_with("/brood/claude/") && *t != "/brood/claude-plugins")
            .collect();
        assert_eq!(
            targets,
            [
                "/workspaces/alpha",
                "/brood/claude",
                "/brood/gh/hosts.yml",
                "/brood/git"
            ]
        );
        assert!(
            created
                .env
                .contains(&"CLAUDE_CONFIG_DIR=/brood/claude".to_string())
        );
        assert!(created.env.contains(&"GH_CONFIG_DIR=/brood/gh".to_string()));
    }

    const URL: &str = "https://example.com/team/hello.git";

    /// A tar archive of one file, as the engine's archive API answers.
    fn archive(name: &str, text: &str) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_cksum();
        builder
            .append_data(&mut header, name, text.as_bytes())
            .unwrap();
        builder.into_inner().unwrap()
    }

    /// A fake whose volume holds the Definition of `hello`, and the clone itself where `cloned`.
    fn volume_with_definition(cloned: bool) -> FakeBackend {
        let backend = FakeBackend::default();
        let mut files = backend.files.lock().unwrap();
        files.insert(
            "/target/hello/.devcontainer.json".into(),
            archive(
                ".devcontainer.json",
                r#"{ "image": "debian", "remoteUser": "vscode" }"#,
            ),
        );
        if cloned {
            files.insert(
                "/target/hello/.git/config".into(),
                archive("config", &format!("[remote \"origin\"]\n\turl = {URL}\n")),
            );
        }
        drop(files);
        backend
    }

    /// A fake whose volume holds the clone of `hello` with `definition`.
    fn volume_with(definition: &str) -> FakeBackend {
        let backend = volume_with_definition(false);
        backend.files.lock().unwrap().insert(
            "/target/hello/.devcontainer.json".into(),
            archive(".devcontainer.json", definition),
        );
        backend
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_git_urls_workspace_gets_the_logins_only_on_request() {
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        for share_logins in [false, true] {
            phases.lock().unwrap().clear();
            let backend = volume_with_definition(false);
            let request = Request {
                logins: share_logins.then_some(Logins::HOST),
                ..Request::default()
            };
            start(
                || Ok(&backend),
                URL,
                None,
                "1000:1000",
                &no_env,
                request,
                &progress,
            )
            .await
            .unwrap();
            let created = backend.created.lock().unwrap().last().unwrap().clone();
            let targets: Vec<&str> = created.mounts.iter().map(|m| m.target.as_str()).collect();
            let config_dir = created
                .env
                .contains(&"CLAUDE_CONFIG_DIR=/brood/claude".to_string());
            let named = phases.lock().unwrap().contains(&"logins-withheld");
            if share_logins {
                assert!(
                    targets.contains(&"/brood/claude") && targets.contains(&"/brood/gh/hosts.yml")
                );
                assert!(config_dir && !named, "{targets:?}");
            } else {
                // Only git's configuration, which is no login, and Claude Code's own volume of the
                // Workspace (OPS-claude-data-kept-per-workspace §8).
                assert!(
                    !targets.iter().any(|t| t.starts_with("/brood/")
                        && !["/brood/git", "/brood/claude"].contains(t)),
                    "{targets:?}"
                );
                let claude = created.mounts.iter().find(|m| m.target == "/brood/claude");
                assert!(
                    claude.is_some_and(|m| m.kind == MountKind::Volume
                        && m.source.as_deref() == Some("brood-claude-hello")),
                    "{claude:?}"
                );
                assert!(config_dir && named, "{:?}", created.env);
            }
        }
    }

    /// What the last write of the volume `volume` of git's configuration holds, by path: each
    /// entry's mode and text (SEC-git-config-in-a-volume §6, §8).
    fn volume_written(backend: &FakeBackend, volume: &str) -> BTreeMap<String, (u32, String)> {
        let writes = backend.git_writes.lock().unwrap();
        let (spec, archives) = writes
            .iter()
            .rev()
            .find(|(spec, archives)| {
                spec.mounts[0].source.as_deref() == Some(volume) && !archives.is_empty()
            })
            .unwrap_or_else(|| panic!("no write of {volume}"));
        // The writer mounts the volume writable, and nothing of the host.
        assert!(
            spec.mounts.len() == 1 && !spec.mounts[0].read_only,
            "{spec:?}"
        );
        assert!(crate::host_path(&spec.mounts[0]).is_none(), "{spec:?}");
        let mut held = BTreeMap::new();
        let mut archive = tar::Archive::new(&archives.last().unwrap()[..]);
        for entry in archive.entries().unwrap() {
            let mut entry = entry.unwrap();
            let path = entry.path().unwrap().display().to_string();
            let mode = entry.header().mode().unwrap();
            let mut text = String::new();
            std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
            held.insert(path, (mode, text));
        }
        held
    }

    /// An environment whose home is the test's own.
    fn env_with_home(case: &str) -> (PathBuf, impl Fn(&str) -> Option<String> + Sync) {
        let home =
            std::env::temp_dir().join(format!("brood-ws-home-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let text = home.display().to_string();
        let env = move |name: &str| match name {
            "HOME" => Some(text.clone()),
            "XDG_DATA_HOME" => no_env(name),
            _ => None,
        };
        (home, env)
    }

    // Verifies: SEC-git-config-in-a-volume G-31
    #[tokio::test]
    async fn each_source_gets_the_git_profile_chosen_by_the_call_else_by_git_default() {
        use crate::git_config::Git;
        let (home, env) = env_with_home("git-profile");
        let value = serde_json::json!({
            "work": { "name": "Me", "email": "me@work" },
            "play": { "name": "Me", "email": "me@play" },
        });
        let profiles = crate::git_config::profiles_of(&value).unwrap();
        let brood = home.join(".config/brood/git");
        let settled = |git: Option<&str>, default: Git| Settled {
            request: Request {
                git: git.map(|g| Git::parse(g).unwrap()),
                ..Request::default()
            },
            filled: Filled {
                git_default: default,
                git_profiles: profiles.clone(),
                ..Filled::default()
            },
        };
        let local = folder("git-profile", "alpha", IMAGE);
        let local = local.display().to_string();
        let root = cloned_into("git-profile-into", IMAGE);
        // The call wins over git.default, and git.default over the host's.
        for (git, default, chosen) in [
            (Some("work"), Git::Profile("play".into()), "work"),
            (None, Git::Profile("play".into()), "play"),
            (Some("host"), Git::Profile("play".into()), "host"),
            (None, Git::Host, "host"),
        ] {
            for (case, source, into, backend) in [
                ("local", local.as_str(), None, FakeBackend::default()),
                ("volume", URL, None, volume_with_definition(false)),
                ("into", URL, Some(root.as_path()), FakeBackend::default()),
            ] {
                let _ = std::fs::remove_dir_all(&brood);
                // The settings hold the git profiles, which a start reads its file from.
                crate::settings::change(
                    &env,
                    &[(crate::settings::GIT_PROFILES.into(), Some(value.clone()))],
                )
                .unwrap();
                start(
                    || Ok(&backend),
                    source,
                    into,
                    "1000:1000",
                    &env,
                    settled(git, default.clone()),
                    &|_| {},
                )
                .await
                .unwrap_or_else(|e| panic!("{case} {chosen}: {e}"));
                let created = backend.created.lock().unwrap().last().unwrap().clone();
                assert_eq!(created.labels[GIT_LABEL], chosen, "{case}");
                let name = created.labels[NAME_LABEL].clone();
                let mounted: Vec<_> = created
                    .mounts
                    .iter()
                    .filter(|m| m.target.starts_with("/brood/git"))
                    .map(|m| {
                        (
                            m.kind,
                            m.source.clone().unwrap(),
                            m.target.clone(),
                            m.read_only,
                        )
                    })
                    .collect();
                let volume = format!("brood-git-{name}");
                let own = (
                    brood_devcontainer::MountKind::Volume,
                    volume.clone(),
                    "/brood/git".to_string(),
                    true,
                );
                assert_eq!(mounted, [own], "{case}");
                let system = created
                    .env
                    .iter()
                    .find_map(|v| v.strip_prefix("GIT_CONFIG_SYSTEM="))
                    .map(str::to_string);
                // No folder under brood/git on the host for a new container (§17).
                assert!(!brood.exists(), "{case}");
                let written = volume_written(&backend, &volume);
                if chosen == "host" {
                    assert_eq!(system.as_deref(), Some("/brood/git/host/system"), "{case}");
                    assert_eq!(written["profile/config"].1, "", "{case}");
                    continue;
                }
                // The chosen git profile's file, written into the volume before the start.
                assert_eq!(
                    system.as_deref(),
                    Some("/brood/git/profile/config"),
                    "{case}"
                );
                let text = &written["profile/config"].1;
                assert!(text.contains(&format!("me@{chosen}")), "{case}: {text}");
                assert!(written.contains_key("host/system"), "{case}");
                // Its container starts again, and the start writes the volume anew.
                let mut backend = backend;
                let writes = |b: &FakeBackend| {
                    b.calls
                        .lock()
                        .unwrap()
                        .iter()
                        .filter(|c| **c == format!("write {volume}"))
                        .count()
                };
                let before = writes(&backend);
                backend.info.labels = created.labels.clone();
                backend.info.binds = created
                    .mounts
                    .iter()
                    .filter(|m| m.kind == brood_devcontainer::MountKind::Bind)
                    .map(|m| (m.source.clone().unwrap(), m.target.clone()))
                    .collect();
                for container in backend.containers.lock().unwrap().iter_mut() {
                    container.state = "exited".into();
                }
                start(
                    || Ok(&backend),
                    source,
                    into,
                    "1000:1000",
                    &env,
                    settled(git, default.clone()),
                    &|_| {},
                )
                .await
                .unwrap_or_else(|e| panic!("{case} {chosen} again: {e}"));
                assert_eq!(writes(&backend), before + 1, "{case}");
                assert!(!brood.exists(), "{case}");
            }
        }
        // A name of no git profile is refused by its name, before the engine.
        let backend = FakeBackend::default();
        let error = start(
            || Ok(&backend),
            &local,
            None,
            "1000:1000",
            &env,
            settled(Some("home"), Git::Host),
            &|_| {},
        )
        .await
        .map(|up| up.name)
        .unwrap_err()
        .to_string();
        assert!(error.contains("'home'"), "{error}");
        assert!(backend.created.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-git-config-in-a-volume G-31
    #[tokio::test]
    async fn each_source_gets_the_hosts_git_configuration_and_a_container_keeps_its_own() {
        use crate::git_config::Git;
        let (home, env) = env_with_home("git-start");
        std::fs::create_dir_all(home.join(".config/git")).unwrap();
        std::fs::write(home.join(".config/git/config"), "[user]\n\tname = Host\n").unwrap();
        // A local folder and a Git URL, without a choice: the host's, written into the volume.
        let local = folder("git-start", "alpha", IMAGE);
        let mut backend = FakeBackend::default();
        phases_of(&backend, local.to_str().unwrap(), &env, Request::default()).await;
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(created.labels[GIT_LABEL], "host");
        let written = volume_written(&backend, "brood-git-alpha");
        assert_eq!(written["host/config"].1, "[user]\n\tname = Host\n");
        assert!(!home.join(".config/brood/git").exists());
        let url = volume_with_definition(false);
        phases_of(&url, URL, &env, Request::default()).await;
        let created = url.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(created.labels[GIT_LABEL], "host");
        assert!(
            created
                .mounts
                .iter()
                .any(|m| m.target == "/brood/git" && m.source.as_deref() == Some("brood-git-hello"))
        );
        // The container that exists keeps its choice, and a start of another names it.
        backend.info.labels = backend.created.lock().unwrap()[0].labels.clone();
        let none = Request {
            git: Some(Git::None),
            ..Request::default()
        };
        let count = backend.created.lock().unwrap().len();
        // A start of the stopped container writes the volume anew: what the host removed is gone.
        std::fs::remove_file(home.join(".config/git/config")).unwrap();
        for container in backend.containers.lock().unwrap().iter_mut() {
            container.state = "exited".into();
        }
        let phases = phases_of(&backend, local.to_str().unwrap(), &env, none.clone()).await;
        assert_eq!(backend.created.lock().unwrap().len(), count);
        let written = volume_written(&backend, "brood-git-alpha");
        assert_eq!(written["host/config"].1, "");
        assert!(
            phases.iter().any(|(k, d)| *k == "not-applied"
                && d.contains("'none'")
                && d.contains("'host'")
                && d.contains("--git none")),
            "{phases:?}"
        );
        // Nothing is written into the volume of a running container (§6).
        let writes = backend.git_writes.lock().unwrap().len();
        phases_of(&backend, local.to_str().unwrap(), &env, Request::default()).await;
        assert_eq!(backend.git_writes.lock().unwrap().len(), writes);
        // Nor into a volume without the label, which is none of Brood's; the start says so (§5).
        for (_, labels) in backend.made_volumes.lock().unwrap().iter_mut() {
            labels.clear();
        }
        for container in backend.containers.lock().unwrap().iter_mut() {
            container.state = "exited".into();
        }
        let phases = phases_of(&backend, local.to_str().unwrap(), &env, Request::default()).await;
        assert_eq!(backend.git_writes.lock().unwrap().len(), writes);
        assert!(
            phases
                .iter()
                .any(|(k, d)| *k == "not-applied" && d.contains("brood-git-alpha")),
            "{phases:?}"
        );
        // A label that is no choice is refused by its text, with `brood rm`; one whose git
        // profile is gone, with the rebuild that makes it anew (§12).
        for (label, says) in [
            ("Work!", "brood rm alpha"),
            ("work", "brood rebuild alpha --git"),
        ] {
            backend.info.labels.insert(GIT_LABEL.into(), label.into());
            let calls = backend.calls.lock().unwrap().len();
            for container in backend.containers.lock().unwrap().iter_mut() {
                container.state = "exited".into();
            }
            let error = start(
                || Ok(&backend),
                local.to_str().unwrap(),
                None,
                "1000:1000",
                &env,
                Request::default(),
                &|_| {},
            )
            .await
            .map(|up| up.name)
            .unwrap_err()
            .to_string();
            assert!(
                error.contains(&format!("'{label}'")) && error.contains(says),
                "{error}"
            );
            let after = backend.calls.lock().unwrap();
            assert!(
                after[calls..].iter().all(|c| !c.starts_with("start ")),
                "{label}: {after:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-git-config-in-a-volume
    #[tokio::test]
    async fn a_volume_of_gits_name_without_the_label_is_refused_before_the_engine_unless_none() {
        let (home, env) = env_with_home("git-foreign");
        let local = folder("git-foreign", "alpha", IMAGE);
        let local = local.display().to_string();
        let root = cloned_into("git-foreign-into", IMAGE);
        // Each source: a local folder, a clone in the volume, and a clone in a host folder.
        for (case, source, into, backend, name) in [
            (
                "local",
                local.as_str(),
                None,
                FakeBackend::default(),
                "alpha",
            ),
            ("volume", URL, None, volume_with_definition(false), "hello"),
            (
                "into",
                URL,
                Some(root.as_path()),
                FakeBackend::default(),
                "hello",
            ),
        ] {
            let volume = format!("brood-git-{name}");
            let foreign = (volume.clone(), HashMap::new());
            backend.made_volumes.lock().unwrap().push(foreign);
            let started = |git: Option<crate::git_config::Git>| {
                start(
                    || Ok(&backend),
                    source,
                    into,
                    "1000:1000",
                    &env,
                    Request {
                        git,
                        ..Request::default()
                    },
                    &|_| {},
                )
            };
            let error = started(None)
                .await
                .map(|up| up.name)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains(&volume) && error.contains("--git none"),
                "{case}: {error}"
            );
            // Nothing of the Workspace was pulled or created, beside a clone's helpers, and
            // nothing was written.
            let calls = backend.calls.lock().unwrap().clone();
            assert!(
                calls.iter().all(|c| !c.starts_with("pull debian")),
                "{case}: {calls:?}"
            );
            let created = backend.created.lock().unwrap().clone();
            assert!(
                created.iter().all(|c| !c.labels.contains_key(NAME_LABEL)),
                "{case}: {created:?}"
            );
            assert!(backend.git_writes.lock().unwrap().is_empty(), "{case}");
            // Without git's configuration, the volume is none of the start's business.
            started(Some(crate::git_config::Git::None))
                .await
                .unwrap_or_else(|e| panic!("{case}: {e}"));
            assert!(backend.git_writes.lock().unwrap().is_empty(), "{case}");
            let made = backend.made_volumes.lock().unwrap().clone();
            assert!(made.contains(&(volume, HashMap::new())), "{case}: {made:?}");
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-git-config-in-a-volume
    #[tokio::test]
    async fn a_failed_write_of_the_volume_fails_the_start_by_the_volume_and_the_cause() {
        let (home, env) = env_with_home("git-write-fails");
        let marker = "MARKER-OF-THE-HOST";
        std::fs::write(
            home.join(".gitconfig"),
            format!("[user]\n\tname = {marker}\n"),
        )
        .unwrap();
        let local = folder("git-write-fails", "alpha", IMAGE);
        let backend = FakeBackend {
            git_write_fails: Some("no space left on device".into()),
            ..FakeBackend::default()
        };
        async fn run(
            backend: &FakeBackend,
            source: &Path,
            env: &(dyn Fn(&str) -> Option<String> + Sync),
        ) -> Result<Up, CoreError> {
            let source = source.to_str().unwrap();
            start(
                || Ok(backend),
                source,
                None,
                "1000:1000",
                env,
                Request::default(),
                &|_| {},
            )
            .await
        }
        let error = run(&backend, &local, &env)
            .await
            .map(|up| up.name)
            .unwrap_err()
            .to_string();
        for said in ["brood-git-alpha", "no space left on device"] {
            assert!(error.contains(said), "{said}: {error}");
        }
        assert!(!error.contains(marker), "{error}");
        assert!(backend.created.lock().unwrap().is_empty());
        // At a start of the stopped container too: it does not start.
        let mut backend = backend;
        backend.git_write_fails = None;
        run(&backend, &local, &env).await.unwrap();
        backend.info.labels = backend.created.lock().unwrap()[0].labels.clone();
        for container in backend.containers.lock().unwrap().iter_mut() {
            container.state = "exited".into();
        }
        backend.git_write_fails = Some("no space left on device".into());
        let calls = backend.calls.lock().unwrap().len();
        let error = run(&backend, &local, &env)
            .await
            .map(|up| up.name)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("brood-git-alpha") && !error.contains(marker),
            "{error}"
        );
        let after = backend.calls.lock().unwrap();
        assert!(
            after[calls..].iter().all(|c| !c.starts_with("start ")),
            "{after:?}"
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-git-config-in-a-volume
    #[tokio::test]
    async fn the_removal_removes_the_labelled_volume_after_the_container_and_keeps_another() {
        use crate::git_config::{VolumeGone, remove_after_workspace};
        let file = folder("git-rm", "state", "{}")
            .join("brood")
            .join("current");
        let volume = "brood-git-alpha".to_string();
        for (labels, fails, gone) in [
            (
                crate::own_volume::labels("/src/alpha"),
                None,
                VolumeGone::Removed(volume.clone()),
            ),
            (HashMap::new(), None, VolumeGone::None),
            (
                crate::own_volume::labels("/src/alpha"),
                Some("volume is in use".to_string()),
                VolumeGone::Stays {
                    volume: volume.clone(),
                    why: "the container engine failed: volume is in use".into(),
                },
            ),
        ] {
            let mut backend = FakeBackend::with(&[("1", "alpha", "/src/alpha")]);
            backend.remove_volume_fails = fails;
            let made = (volume.clone(), labels);
            backend.made_volumes.lock().unwrap().push(made);
            remove(&backend, "alpha", &file, None).await.unwrap();
            let said = remove_after_workspace(&backend, "alpha").await;
            assert_eq!(said, gone);
            let calls = backend.calls.lock().unwrap().clone();
            let expected: &[&str] = match &gone {
                VolumeGone::None => &["remove 1"],
                _ => &["remove 1", "remove volume brood-git-alpha"],
            };
            assert_eq!(calls, expected);
            // A fault names the volume and how to remove it by hand.
            match &gone {
                VolumeGone::None => assert_eq!(said.said(), None),
                VolumeGone::Removed(_) => assert!(said.said().unwrap().contains(&volume)),
                VolumeGone::Stays { .. } => {
                    let line = said.said().unwrap();
                    assert!(line.contains("docker volume rm brood-git-alpha"), "{line}");
                }
            }
        }
    }

    // Verifies: SEC-git-config-in-a-volume
    #[tokio::test]
    async fn a_definition_that_sets_gits_system_level_is_refused_before_the_engine_unless_none() {
        let (home, env) = env_with_home("git-conflict");
        // The containers of the Workspace made, beside a clone's helpers.
        let workspaces_made = |backend: &FakeBackend| {
            let created = backend.created.lock().unwrap();
            created
                .iter()
                .filter(|c| c.labels.contains_key(NAME_LABEL))
                .count()
        };
        for (case, definition) in [
            r#"{ "image": "debian", "containerEnv": { "GIT_CONFIG_SYSTEM": "/x" } }"#,
            r#"{ "image": "debian", "remoteEnv": { "GIT_CONFIG_NOSYSTEM": "1" } }"#,
            r#"{ "image": "debian", "mounts": [ "type=volume,source=g,target=/brood/git" ] }"#,
        ]
        .into_iter()
        .enumerate()
        {
            // Each source: a local folder, a clone in the volume, and a clone in a host folder.
            let local = folder(&format!("git-conflict-{case}"), "alpha", definition);
            let local = local.display().to_string();
            let root = cloned_into(&format!("git-conflict-into-{case}"), definition);
            for (source, into, backend) in [
                (local.as_str(), None, FakeBackend::default()),
                (URL, None, volume_with(definition)),
                (URL, Some(root.as_path()), FakeBackend::default()),
            ] {
                let up = |git: Option<crate::git_config::Git>| {
                    start(
                        || Ok(&backend),
                        source,
                        into,
                        "1000:1000",
                        &env,
                        Request {
                            git,
                            ..Request::default()
                        },
                        &|_| {},
                    )
                };
                let error = up(None).await.map(|up| up.name).unwrap_err().to_string();
                assert!(error.contains("--git none"), "{source}: {error}");
                assert_eq!(workspaces_made(&backend), 0, "{source}: {definition}");
                if source == local {
                    assert!(backend.calls.lock().unwrap().is_empty(), "{definition}");
                }
                up(Some(crate::git_config::Git::None))
                    .await
                    .unwrap_or_else(|e| panic!("{source} {definition}: {e}"));
                let created = backend.created.lock().unwrap().last().unwrap().clone();
                assert_eq!(workspaces_made(&backend), 1, "{source}");
                assert!(
                    created
                        .env
                        .iter()
                        .all(|e| !e.starts_with("GIT_CONFIG_SYSTEM=/brood")),
                    "{source}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    /// A start that names `logins`.
    fn asked(logins: Logins) -> Request {
        Request {
            logins: Some(logins),
            ..Request::default()
        }
    }

    /// Starts `source` with `request`, and returns each phase with its detail.
    async fn phases_of(
        backend: &FakeBackend,
        source: &str,
        env: &(dyn Fn(&str) -> Option<String> + Sync),
        request: impl Into<Settled>,
    ) -> Vec<(&'static str, String)> {
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| {
            let detail = p.detail().unwrap_or_default().to_string();
            phases.lock().unwrap().push((p.key(), detail));
        };
        start(
            || Ok(backend),
            source,
            None,
            "1000:1000",
            env,
            request,
            &progress,
        )
        .await
        .unwrap();
        phases.into_inner().unwrap()
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_login_the_host_lacks_is_named_and_what_its_file_holds_reaches_no_phase() {
        let (home, env) = env_with_home("missing");
        let missing = |phases: &[(&str, String)]| {
            let found = phases.iter().find(|(k, _)| *k == "logins-missing");
            found.map(|(_, d)| d.clone()).unwrap_or_default()
        };
        let phases = phases_of(&volume_with(IMAGE), URL, &env, asked(Logins::HOST)).await;
        assert!(
            missing(&phases).contains("no login of Claude Code or gh"),
            "{phases:?}"
        );
        // One the choice withholds is not missing.
        let claude = Logins::parse("host:claude").unwrap();
        let phases = phases_of(&volume_with(IMAGE), URL, &env, asked(claude.clone())).await;
        let said = missing(&phases);
        assert!(
            said.contains("no login of Claude Code;") && !said.contains("gh"),
            "{said}"
        );
        assert_eq!(super::said(&claude), "the Claude Code login of the host");
        // The file is told by its name alone.
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::write(home.join(".claude/.credentials.json"), "top-secret").unwrap();
        let phases = phases_of(&volume_with(IMAGE), URL, &env, asked(Logins::HOST)).await;
        assert!(missing(&phases).contains("no login of gh;"), "{phases:?}");
        assert!(!format!("{phases:?}").contains("top-secret"));
        std::fs::create_dir_all(home.join(".config/gh")).unwrap();
        // An empty one, as Brood makes it, holds no login.
        std::fs::write(home.join(".config/gh/hosts.yml"), "").unwrap();
        let phases = phases_of(&volume_with(IMAGE), URL, &env, asked(Logins::HOST)).await;
        assert!(missing(&phases).contains("no login of gh;"), "{phases:?}");
        std::fs::write(home.join(".config/gh/hosts.yml"), "github.com: {}").unwrap();
        let phases = phases_of(&volume_with(IMAGE), URL, &env, asked(Logins::HOST)).await;
        assert_eq!(missing(&phases), "");
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-home-via-workspace-and-logins
    #[test]
    fn a_start_with_the_hosts_logins_refuses_a_mount_of_the_hosts_copy() {
        let local = folder(
            "mounts-copy",
            "alpha",
            r#"{ "image": "debian", "mounts": [ "source=${localEnv:HOME}/.cache,target=/c,type=bind" ] }"#,
        );
        // In the home, the home refuses it first; its copies lie in brood's own cache folder.
        let error = plan(&local, &no_env).unwrap_err().to_string();
        assert!(error.contains("lies in the home"), "{error}");
        let cache = std::env::temp_dir().join(format!("brood-ws-cache-{}", std::process::id()));
        let elsewhere = {
            let cache = cache.display().to_string();
            move |name: &str| match name {
                "XDG_CACHE_HOME" => Some(cache.clone()),
                other => no_env(other),
            }
        };
        let local = folder(
            "mounts-copy-elsewhere",
            "alpha",
            r#"{ "image": "debian", "mounts": [ "source=${localEnv:XDG_CACHE_HOME},target=/c,type=bind" ] }"#,
        );
        let error = plan(&local, &elsewhere).unwrap_err().to_string();
        assert!(error.contains("meets brood's own folder"), "{error}");
        assert!(
            error.contains(&format!("{}/brood", cache.display())),
            "{error}"
        );
    }

    // Verifies: SEC-logins-host-or-none-chosen G-30
    #[tokio::test]
    async fn the_default_logins_hold_for_a_local_folder_and_never_for_a_git_url() {
        let (home, env) = env_with_home("default-logins");
        let local = folder("default-logins", "alpha", IMAGE);
        std::fs::create_dir_all(local.join(".git")).unwrap();
        let remote = |url: &str| {
            let config = format!("[remote \"origin\"]\n\tpushurl = {url}\n");
            std::fs::write(local.join(".git/config"), config).unwrap();
        };
        let github = "https://github.com/me/alpha.git";
        use crate::logins::{Defaults, GhDefault};
        for (claude, gh, url, label, by_remote) in [
            (true, GhDefault::On, github, "host", None),
            (false, GhDefault::Off, github, "none", None),
            (true, GhDefault::Off, github, "host:claude", None),
            (
                false,
                GhDefault::On,
                "https://gitlab.com/me/a",
                "host:gh",
                None,
            ),
            (true, GhDefault::Auto, github, "host", Some(github)),
            (false, GhDefault::Auto, github, "host:gh", Some(github)),
            (
                true,
                GhDefault::Auto,
                "https://gitlab.com/me/a",
                "host:claude",
                Some("no GitHub"),
            ),
        ] {
            remote(url);
            let request = Settled {
                filled: Filled {
                    default_logins: Defaults { claude, gh },
                    ..Filled::default()
                },
                ..Settled::default()
            };
            let backend = FakeBackend::default();
            let source = local.to_str().unwrap();
            let phases = phases_of(&backend, source, &env, request.clone()).await;
            let created = backend.created.lock().unwrap().last().unwrap().clone();
            assert_eq!(created.labels[LOGINS_LABEL], label);
            let withheld = phases.iter().any(|(k, _)| *k == "logins-withheld");
            assert_eq!(withheld, label == "none", "{label}");
            let told = phases.iter().find(|(k, _)| *k == "logins-by-remote");
            match (told, by_remote) {
                (Some((_, said)), Some(names)) => assert!(said.contains(names), "{said}"),
                (None, None) => {}
                _ => panic!("{label}: {phases:?}"),
            }
            // A Git URL gets none, whatever the keys say, and no remote is asked.
            let backend = volume_with_definition(false);
            let phases = phases_of(&backend, URL, &env, request).await;
            let created = backend.created.lock().unwrap().last().unwrap().clone();
            assert_eq!(created.labels[LOGINS_LABEL], "none", "{label}");
            assert!(phases.iter().all(|(k, _)| *k != "logins-by-remote"));
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_container_keeps_the_logins_it_was_created_with_and_the_start_says_so() {
        let (home, env) = env_with_home("kept-logins");
        let local = folder("kept-logins", "alpha", IMAGE);
        let source = local.to_str().unwrap();
        // The test's `start` gives each start another default folder of Claude Code's data, which
        // the start names as moved; the setting gives every start here the one the container keeps.
        let filled = Filled {
            claude_data: Some(home.join("data")),
            ..Filled::default()
        };
        let asked = |logins: Logins| Settled {
            request: Request {
                logins: Some(logins),
                ..Request::default()
            },
            filled: filled.clone(),
        };
        let mut backend = FakeBackend::default();
        let work = || asked(Logins::parse("host:claude").unwrap());
        phases_of(&backend, source, &env, work()).await;
        let count = backend.created.lock().unwrap().len();
        let labels = backend.created.lock().unwrap()[count - 1].labels.clone();
        backend.info.labels = labels;
        let phases = phases_of(&backend, source, &env, asked(Logins::HOST)).await;
        assert_eq!(backend.created.lock().unwrap().len(), count);
        assert!(
            phases.iter().any(|(k, d)| {
                *k == "not-applied" && d.contains("'host'") && d.contains("'host:claude'")
            }),
            "{phases:?}"
        );
        // The login it lacks is the host's, which holds none here.
        assert!(phases.iter().any(|(k, _)| *k == "logins-missing"));
        let phases = phases_of(&backend, source, &env, work()).await;
        assert!(phases.iter().all(|(k, _)| *k != "not-applied"));
        // One made before the label keeps its logins too, and the start says that as well.
        backend.info.labels.clear();
        let phases = phases_of(&backend, source, &env, asked(Logins::NONE)).await;
        assert!(
            phases
                .iter()
                .any(|(k, d)| *k == "not-applied" && d.contains("keeps those it was made with")),
            "{phases:?}"
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: ARC-record-labels-in-one-module SEC-logins-host-or-none-chosen
    // Verifies: SEC-host-display-only-where-asked SEC-git-config-in-a-volume
    // Verifies: OPS-claude-data-kept-per-workspace API-daemon-exposes-app-ports
    // Verifies: SEC-host-ports-allowed-per-start
    #[tokio::test]
    async fn a_start_names_each_kept_choice_it_asks_and_the_container_lacks() {
        use crate::git_config::Git;
        use crate::labels::{Chosen, Kept};
        let (home, env) = env_with_home("kept-choices");
        let definition =
            r#"{ "image": "debian", "customizations": { "brood": { "hostPorts": [9222] } } }"#;
        let local = folder("kept-choices", "alpha", definition);
        let source = local.to_str().unwrap();
        let mut backend = FakeBackend::default();
        // One folder of Claude Code's data for every start, unless a field below changes it.
        let filled = Filled {
            claude_data: Some(home.join("data")),
            ..Filled::default()
        };
        let settled = |request: Request| Settled {
            request,
            filled: filled.clone(),
        };
        phases_of(&backend, source, &env, settled(Request::default())).await;
        let count = backend.created.lock().unwrap().len();
        let made = backend.created.lock().unwrap()[count - 1].labels.clone();
        // Each field of what the container kept: the choice it was made with, the label changed
        // so that it lacks what this start asks, and the text of the phase that names it. A field
        // added to `Kept` fails to compile here until it is treated.
        let Kept {
            logins,
            display,
            git,
            claude_data,
            exposed,
            host_ports,
            app_ports,
            collector_port,
        } = Kept::read(&made, "alpha", Chosen::default()).unwrap();
        let mut labels = made.clone();
        let mut request = Request::default();
        let mut named = Vec::new();
        assert_ne!(logins, Some(Logins::HOST));
        request.logins = Some(Logins::HOST);
        named.push("the logins 'host'");
        assert!(!display);
        request.display = true;
        named.push("the display, which");
        assert_eq!(git, Some(Git::Host));
        labels.insert(GIT_LABEL.into(), "none".into());
        request.git = Some(Git::Host);
        named.push("the git configuration 'host'");
        assert!(claude_data.is_some());
        let elsewhere = home.join("elsewhere/alpha").display().to_string();
        labels.insert(crate::labels::CLAUDE_DATA_LABEL.into(), elsewhere);
        named.push("of Claude Code's data");
        assert!(exposed.is_empty());
        labels.insert(EXPOSED_LABEL.into(), "0.0.0.0:4320".into());
        named.push("the addresses of appPort");
        assert_eq!(host_ports, [9222]);
        labels.remove(HOST_PORTS_LABEL);
        named.push("customizations.brood.hostPorts");
        // The pairs of `appPort` and the collector's port are no choice a start asks: they follow
        // the Definition and the telemetry, and the forwards of the daemon read them.
        assert!(app_ports.is_empty());
        assert_eq!(collector_port, None);
        backend.info.labels = labels;
        let phases = phases_of(&backend, source, &env, settled(request)).await;
        assert_eq!(backend.created.lock().unwrap().len(), count);
        for name in named {
            assert!(
                phases
                    .iter()
                    .any(|(k, d)| *k == "not-applied" && d.contains(name)),
                "{name}: {phases:?}"
            );
        }
        // Asked as it was made, the same container names none of them.
        backend.info.labels = made;
        let phases = phases_of(&backend, source, &env, settled(Request::default())).await;
        assert!(
            phases.iter().all(|(k, _)| *k != "not-applied"),
            "{phases:?}"
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    /// The mark of the one clone `env`'s record holds.
    fn recorded_mark(home: &Path) -> String {
        let text = std::fs::read_to_string(home.join(".config/brood/clones.json")).unwrap();
        let clones: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&text).unwrap();
        assert_eq!(clones.len(), 1, "{text}");
        clones.keys().next().unwrap().clone()
    }

    /// Puts the `.git/config` of a clone of `origin` with `mark` at `hello` in the volume.
    fn set_clone(backend: &FakeBackend, origin: &str, mark: Option<&str>) {
        let mark = mark.map_or(String::new(), |m| format!("[brood]\n\tclone = {m}\n"));
        let config = format!("{mark}[remote \"origin\"]\n\turl = {origin}\n");
        backend.files.lock().unwrap().insert(
            "/target/hello/.git/config".into(),
            archive("config", &config),
        );
    }

    fn trusting(logins: Logins) -> Settled {
        Settled {
            filled: Filled {
                trusted: vec![Trusted {
                    source: "example.com/team/*".into(),
                    logins,
                }],
                ..Filled::default()
            },
            ..Settled::default()
        }
    }

    // Verifies: SEC-logins-host-or-none-chosen G-30
    #[tokio::test]
    async fn a_trusted_source_gives_its_logins_to_a_clone_brood_recorded_and_to_no_other() {
        let (home, env) = env_with_home("trusted");
        let label = |backend: &FakeBackend| {
            let created = backend.created.lock().unwrap().last().unwrap().clone();
            created.labels[LOGINS_LABEL].clone()
        };
        let detail = |phases: &[(&str, String)], key: &str| {
            let found = phases.iter().find(|(k, _)| *k == key);
            found.map(|(_, d)| d.clone()).unwrap_or_default()
        };
        // A new clone.
        let backend = volume_with_definition(false);
        let request = trusting(Logins::parse("host:claude").unwrap());
        let phases = phases_of(&backend, URL, &env, request.clone()).await;
        assert_eq!(label(&backend), "host:claude");
        let given = detail(&phases, "logins-trusted");
        assert!(
            given.contains("example.com/team/*") && given.contains("Claude Code login"),
            "{given}"
        );
        assert_eq!(detail(&phases, "logins-withheld"), "");
        // The same clone again, after its container is gone, by the mark the record holds.
        let mark = recorded_mark(&home);
        let backend = volume_with_definition(false);
        set_clone(&backend, URL, Some(&mark));
        phases_of(&backend, URL, &env, request.clone()).await;
        assert_eq!(label(&backend), "host:claude");
        // One without a mark, as of an older brood, and one whose mark nobody recorded.
        for mark in [None, Some("00112233445566778899aabbccddeeff")] {
            let backend = volume_with_definition(false);
            set_clone(&backend, URL, mark);
            let phases = phases_of(&backend, URL, &env, request.clone()).await;
            assert_eq!(label(&backend), "none", "{mark:?}");
            let why = detail(&phases, "logins-withheld");
            assert!(
                why.contains("no record") && why.contains("--logins"),
                "{why}"
            );
            assert_eq!(detail(&phases, "logins-trusted"), "");
        }
        // What the call names wins, and `none` takes a source out.
        let named = Settled {
            request: Request {
                logins: Some(Logins::NONE),
                ..Request::default()
            },
            ..request
        };
        for request in [named, trusting(Logins::NONE)] {
            let backend = volume_with_definition(false);
            phases_of(&backend, URL, &env, request).await;
            assert_eq!(label(&backend), "none");
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_clone_whose_mark_is_recorded_for_another_url_is_refused_for_every_choice() {
        let (home, env) = env_with_home("forged");
        let other = "https://evil.example/any/hello.git";
        let backend = volume_with_definition(false);
        phases_of(&backend, other, &env, Request::default()).await;
        let mark = recorded_mark(&home);
        for logins in [None, Some(Logins::HOST), Some(Logins::NONE)] {
            // Its Workspace wrote the trusted URL into its own clone.
            let backend = volume_with_definition(false);
            set_clone(&backend, URL, Some(&mark));
            let request = Settled {
                request: Request {
                    logins,
                    ..Request::default()
                },
                ..trusting(Logins::HOST)
            };
            let start = plan_url_with(&backend, URL, None, "1:1", &env, request, &|_| {});
            let error = start.await.unwrap_err().to_string();
            assert!(
                error.contains(other) && error.contains("changed since"),
                "{error}"
            );
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_trusted_source_gives_logins_alone_and_says_why_a_definition_is_refused() {
        let (home, env) = env_with_home("trusted-alone");
        let fails = async |definition: &str, mark: Option<&str>| {
            let backend = volume_with(definition);
            if let Some(mark) = mark {
                set_clone(&backend, URL, Some(mark));
            }
            let request = trusting(Logins::HOST);
            let started = start(|| Ok(&backend), URL, None, "1:1", &env, request, &|_| {});
            started.await.err().map(|e| e.to_string())
        };
        let command = r#"{ "image": "debian", "initializeCommand": "true" }"#;
        let error = fails(command, None).await.unwrap();
        assert!(error.contains("--allow-host-command"), "{error}");
        // With the login, what else a Definition reaches still takes its permission, and the
        // refusal of another clone says why the entry gave nothing.
        let mounts = r#"{ "image": "debian", "mounts": [
            "source=/brood-none/x,target=/c,type=bind" ] }"#;
        let error = fails(mounts, None).await.unwrap();
        assert!(error.contains("--allow-host-path"), "{error}");
        let token = r#"{ "image": "debian", "containerEnv": { "T": "${localEnv:GH_TOKEN}" } }"#;
        let error = fails(token, Some("ffffffffffffffffffffffffffffffff"))
            .await
            .unwrap();
        assert!(
            error.contains("names the logins it gets") && error.contains("no record"),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-host-access-asked-each-start
    #[tokio::test]
    async fn neither_a_trusted_source_nor_an_earlier_start_allows_a_path_or_a_variable() {
        let (home, env) = env_with_home("not-kept");
        let definition = r#"{ "image": "debian", "containerEnv": { "E": "${localEnv:EDITOR}" },
            "mounts": [ "source=/brood-none/data,target=/data,type=bind" ] }"#;
        let allowing = |allow: bool| {
            let mut request = trusting(Logins::HOST);
            if allow {
                request
                    .request
                    .allowed
                    .paths
                    .push("/brood-none/data".into());
                request.request.allowed.env.push("EDITOR".into());
            }
            request
        };
        // Each start is of a new container: the first one's is gone.
        for allow in [false, true, false] {
            let backend = volume_with(definition);
            let request = allowing(allow);
            let started = start(|| Ok(&backend), URL, None, "1:1", &env, request, &|_| {}).await;
            match started {
                Ok(_) => assert!(allow),
                Err(CoreError::HostAccess(asked)) => {
                    assert!(!allow);
                    assert_eq!((asked.paths.len(), asked.env.len()), (1, 1));
                }
                Err(e) => panic!("{e}"),
            }
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-host-access-asked-each-start
    #[tokio::test]
    async fn a_variable_a_start_reads_for_an_existing_container_is_asked_for() {
        let (home, env) = env_with_home("existing");
        let start_of = async |property: &str, state: &str, marked: bool, allow: &[&str]| {
            let backend = volume_with(&format!(r#"{{ "image": "debian", {property} }}"#));
            backend
                .containers
                .lock()
                .unwrap()
                .push(crate::ContainerSummary {
                    id: "old".into(),
                    labels: HashMap::from([
                        (NAME_LABEL.to_string(), "hello".to_string()),
                        (SOURCE_LABEL.to_string(), URL.to_string()),
                    ]),
                    state: state.into(),
                });
            let code = if marked { 0 } else { 1 };
            let answer = (CREATED_MARKER.to_string(), code, String::new());
            backend.run_answers.lock().unwrap().push(answer);
            let mut request = Request::default();
            request.allowed.env = allow.iter().map(|n| n.to_string()).collect();
            match start(|| Ok(&backend), URL, None, "1:1", &env, request, &|_| {}).await {
                Ok(_) => Vec::new(),
                Err(CoreError::HostAccess(asked)) => {
                    assert!(asked.paths.is_empty());
                    asked.env
                }
                Err(e) => panic!("{e}"),
            }
        };
        let none = Vec::<String>::new();
        let post_start = r#""postStartCommand": "echo ${localEnv:SECRET}""#;
        assert_eq!(start_of(post_start, "exited", true, &[]).await, ["SECRET"]);
        assert_eq!(
            start_of(post_start, "exited", true, &["SECRET"]).await,
            none
        );
        assert_eq!(start_of(post_start, "running", true, &[]).await, none);
        let create = r#""postCreateCommand": { "a": ["echo", "${localEnv:SECRET}"] }"#;
        for state in ["exited", "running"] {
            assert_eq!(start_of(create, state, true, &[]).await, none);
            assert_eq!(start_of(create, state, false, &[]).await, ["SECRET"]);
            assert_eq!(start_of(create, state, false, &["SECRET"]).await, none);
        }
        for property in ["workspaceFolder", "remoteUser", "containerUser"] {
            let of = format!(r#""{property}": "/${{localEnv:SECRET}}""#);
            assert_eq!(start_of(&of, "running", true, &[]).await, ["SECRET"]);
        }
        // What the container keeps from its creation is not read again.
        let kept = r#""containerEnv": { "E": "${localEnv:SECRET}" }"#;
        assert_eq!(start_of(kept, "exited", true, &[]).await, none);
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-host-access-asked-each-start SEC-lifecycle-and-host-commands
    #[tokio::test]
    async fn a_start_by_folder_asks_as_a_git_url_where_its_container_is_one() {
        let (home, env) = env_with_home("by-folder");
        let definition = r#"{ "image": "debian", "initializeCommand": "touch RAN",
            "postStartCommand": "echo ${localEnv:SECRET}" }"#;
        let root = cloned_into("by-folder", definition);
        let clone = std::fs::canonicalize(root.join("hello")).unwrap();
        let source = clone.display().to_string();
        let ran = clone.join("RAN");
        let start_of = async |label: Option<&str>, has_container: bool, request: Request| {
            let _ = std::fs::remove_file(&ran);
            let backend = FakeBackend::default();
            if has_container {
                let mut labels = HashMap::from([
                    (NAME_LABEL.to_string(), "hello".to_string()),
                    (SOURCE_LABEL.to_string(), source.clone()),
                    (LOGINS_LABEL.to_string(), "host".to_string()),
                ]);
                labels.extend(label.map(|l| (FROM_URL_LABEL.to_string(), l.to_string())));
                let summary = crate::ContainerSummary {
                    id: "old".into(),
                    labels,
                    state: "exited".into(),
                };
                backend.containers.lock().unwrap().push(summary);
                let answer = (CREATED_MARKER.to_string(), 0, String::new());
                backend.run_answers.lock().unwrap().push(answer);
            }
            let up = start(
                || Ok(&backend),
                &source,
                None,
                "1:1",
                &env,
                request,
                &|_| {},
            )
            .await;
            (up.map(|_| ()), ran.exists())
        };
        let allowing = |env: &[&str], command: bool| {
            let mut request = Request {
                allow_host_command: command,
                ..Request::default()
            };
            request.allowed.env = env.iter().map(|n| n.to_string()).collect();
            request
        };
        // The folder is the user's own without such a container, and by one that says so.
        for (label, has_container) in [(None, false), (None, true), (Some("false"), true)] {
            let (up, ran) = start_of(label, has_container, Request::default()).await;
            assert!(up.is_ok() && ran, "{label:?} {has_container}: {up:?}");
        }
        let asks = async |label: Option<&str>| {
            let (up, ran) = start_of(label, true, Request::default()).await;
            let Err(CoreError::HostAccess(asked)) = up else {
                panic!("{label:?}: {up:?}");
            };
            assert_eq!((asked.env.as_slice(), ran), (&["SECRET".into()][..], false));
            let said = asked.to_string();
            assert!(said.contains("--allow-host-env SECRET"), "{said}");
            assert!(said.contains(&format!("brood up {source}")), "{said}");
            let (up, ran) = start_of(label, true, allowing(&["SECRET"], false)).await;
            assert!(matches!(up, Err(CoreError::HostCommand { .. })), "{up:?}");
            assert!(!ran);
            let (up, ran) = start_of(label, true, allowing(&["SECRET"], true)).await;
            assert!(up.is_ok() && ran, "{up:?}");
        };
        asks(Some("true")).await;
        // A container of a brood before the label, by the record alone.
        clones::record(&env, URL, Some(&clone)).unwrap();
        asks(None).await;
        // A label that says the folder is the user's own wins over Brood's record and its mark.
        let config = clone.join(".git/config");
        let text = std::fs::read_to_string(&config).unwrap();
        std::fs::write(&config, format!("{text}[brood]\n\tclone = a-mark\n")).unwrap();
        let (up, ran) = start_of(Some("false"), true, Request::default()).await;
        assert!(up.is_ok() && ran, "{up:?}");
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_clone_in_the_volume_refused_for_the_logins_names_their_programs() {
        let read = |names: &[&str]| {
            let env: Vec<String> = names
                .iter()
                .map(|n| format!(r#""{n}": "${{localEnv:{n}}}""#))
                .collect();
            format!(
                r#"{{ "image": "debian", "containerEnv": {{ {} }} }}"#,
                env.join(", ")
            )
        };
        for (definition, programs) in [
            (read(&["GH_TOKEN"]), vec![Login::Gh]),
            (read(&["ANTHROPIC_API_KEY"]), vec![Login::Claude]),
            // A variable of each login: the refusal names both.
            (
                read(&["GH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN"]),
                vec![Login::Claude, Login::Gh],
            ),
        ] {
            let backend = volume_with(&definition);
            let request = Request::default();
            let started = start(|| Ok(&backend), URL, None, "1:1", &no_env, request, &|_| {});
            match started.await {
                Err(CoreError::Logins { logins, .. }) => {
                    assert_eq!(logins, programs, "{definition}")
                }
                other => panic!("{definition}: {:?}", other.map(|_| ())),
            }
        }
        // A mount of a login's folder is refused as a mount of the home, which names no login: no
        // choice of logins lifts it (SEC-home-via-workspace-and-logins §8).
        let mount = r#"{ "image": "debian", "mounts": [ "source=${localEnv:HOME}/.claude/x,target=/c,type=bind" ] }"#;
        let backend = volume_with(mount);
        let started = start(
            || Ok(&backend),
            URL,
            None,
            "1:1",
            &no_env,
            Request::default(),
            &|_| {},
        );
        match started.await {
            Err(CoreError::Workspace(why)) => assert!(why.contains("lies in the home"), "{why}"),
            other => panic!("{mount}: {:?}", other.map(|_| ())),
        }
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[test]
    fn a_local_folder_refused_for_the_logins_names_each_program_it_reaches() {
        let (_home, env) = env_with_home("refused-programs");
        let token = r#""containerEnv": { "T": "${localEnv:GH_TOKEN}" }"#;
        let none = || Logins::parse("none").unwrap();
        for (case, property, choice, programs) in [
            // A variable of each login.
            (
                "both",
                format!(r#"{token}, "remoteEnv": {{ "A": "${{localEnv:ANTHROPIC_API_KEY}}" }}"#),
                none(),
                vec![Login::Claude, Login::Gh],
            ),
            // A variable of gh, where only Claude Code's login is given.
            (
                "one",
                token.to_string(),
                Logins::parse("host:claude").unwrap(),
                vec![Login::Gh],
            ),
        ] {
            let source = folder(
                case,
                "alpha",
                &format!(r#"{{ "image": "debian", {property} }}"#),
            );
            let request = Request::default();
            match plan_folder(
                &source,
                &env,
                SourceKind::Folder,
                request.into(),
                (choice, Trust::Unasked),
            ) {
                Err(CoreError::Logins { logins, .. }) => assert_eq!(logins, programs, "{case}"),
                other => panic!("{case}: {:?}", other.map(|_| ())),
            }
        }
    }

    // Verifies: SEC-logins-host-or-none-chosen SEC-engine-socket-kept-out
    #[tokio::test]
    async fn the_engines_socket_is_left_out_before_the_logins_judge_the_mounts() {
        // The engine's socket lies in Brood's settings folder, which a Workspace without logins
        // may not reach: its mount is left out, and so is not refused for the logins.
        let (home, env) = env_with_home("socket-in-settings");
        let socket = home.join(".config/brood/engine.sock");
        std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
        std::fs::write(&socket, "").unwrap();
        let host = format!("unix://{}", socket.display());
        let env = move |name: &str| match name {
            "DOCKER_HOST" => Some(host.clone()),
            other => env(other),
        };
        let definition = format!(
            r#"{{ "image": "debian", "mounts": [ "source={},target=/var/run/docker.sock,type=bind" ] }}"#,
            socket.display()
        );
        let source = folder("socket-in-settings", "alpha", &definition);
        let choice = (Logins::NONE, Trust::Unasked);
        let planned = plan_folder(
            &source,
            &env,
            SourceKind::Folder,
            Request::default().into(),
            choice,
        );
        assert!(planned.is_ok(), "{:?}", planned.map(|_| ()));
        let backend = volume_with(&definition);
        let started = start(
            || Ok(&backend),
            URL,
            None,
            "1:1",
            &env,
            Request::default(),
            &|_| {},
        );
        assert!(!matches!(started.await, Err(CoreError::Logins { .. })));
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[test]
    fn a_trusted_source_that_gave_no_login_keeps_the_programs_a_refusal_names() {
        let refused = CoreError::Logins {
            logins: vec![Login::Gh],
            message: "refused".into(),
        };
        match Trust::Withheld("why".into()).explain(refused) {
            CoreError::Logins { logins, message } => {
                assert_eq!(logins, [Login::Gh]);
                assert_eq!(message, "refused. Here, why");
            }
            other => panic!("{other:?}"),
        }
    }

    // Verifies: SEC-host-access-asked-each-start SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_recorded_clone_started_by_folder_is_judged_by_its_containers_logins() {
        let (home, env) = env_with_home("by-folder-logins");
        let definition = r#"{ "image": "debian", "remoteEnv": { "T": "${localEnv:GH_TOKEN}" } }"#;
        let root = cloned_into("by-folder-logins", definition);
        let clone = std::fs::canonicalize(root.join("hello")).unwrap();
        clones::record(&env, URL, Some(&clone)).unwrap();
        let source = clone.display().to_string();
        let backend = FakeBackend::default();
        let labels = [
            (NAME_LABEL, "hello"),
            (SOURCE_LABEL, &source),
            (FROM_URL_LABEL, "true"),
            (LOGINS_LABEL, "host"),
        ];
        let summary = crate::ContainerSummary {
            id: "old".into(),
            labels: labels.map(|(k, v)| (k.to_string(), v.to_string())).into(),
            state: "exited".into(),
        };
        backend.containers.lock().unwrap().push(summary);
        let empty = FakeBackend::default();
        // The settings give a local folder no login, with which this is refused.
        let request = Settled {
            filled: Filled {
                default_logins: crate::logins::Defaults::NONE,
                ..Filled::default()
            },
            ..Settled::default()
        };
        assert!(
            plan_by_folder(
                || Ok(&empty),
                &Budget::default(),
                &clone,
                &env,
                request.clone()
            )
            .await
            .is_err()
        );
        let (_, plan) = plan_by_folder(|| Ok(&backend), &Budget::default(), &clone, &env, request)
            .await
            .unwrap();
        assert!(plan.kind.from_url() && plan.choice == Logins::HOST);
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: API-host-folder-reads-bounded SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_recorded_clone_that_does_not_answer_is_not_told_to_be_started_as_a_local_folder() {
        let (home, env) = env_with_home("by-folder-held");
        let root = cloned_into("by-folder-held", IMAGE);
        let clone = std::fs::canonicalize(root.join("hello")).unwrap();
        clones::record(&env, URL, Some(&clone)).unwrap();
        let source = clone.display().to_string();
        let backend = FakeBackend::default();
        let labels = [
            (NAME_LABEL, "hello"),
            (SOURCE_LABEL, &source),
            (FROM_URL_LABEL, "true"),
            (LOGINS_LABEL, "host"),
        ];
        let summary = crate::ContainerSummary {
            id: "old".into(),
            labels: labels.map(|(k, v)| (k.to_string(), v.to_string())).into(),
            state: "exited".into(),
        };
        backend.containers.lock().unwrap().push(summary);
        let local = host_access::made_local(&clone);
        let failed = held_after_each_read(&clone, &clone, async || {
            let budget = Budget::default();
            let planned =
                plan_by_folder(|| Ok(&backend), &budget, &clone, &env, Settled::default());
            let planned = planned.await;
            if let Err(e) = &planned {
                assert!(!e.to_string().contains(&local), "{e}");
            }
            planned.map(|_| ())
        })
        .await;
        // Its `.git/config` is among the reads given up.
        assert!(failed >= 3, "{failed}");
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-host-access-asked-each-start
    #[test]
    fn a_paused_clone_on_the_host_is_rebuilt_and_not_removed() {
        let source = folder("paused-clone", "alpha", IMAGE);
        let mut plan = plan(&source, &no_env).unwrap();
        let paused = Workspace {
            name: plan.name.clone(),
            source: plan.source.clone(),
            state: "paused".into(),
            container: "c1".into(),
            display: false,
            logins: None,
            git: None,
            claude_data: None,
            again: Default::default(),
        };
        for (from_url, volume_clone) in [(false, false), (true, true), (true, false)] {
            let folder = PathBuf::from(&plan.source);
            plan.kind = match (from_url, volume_clone) {
                (false, _) => SourceKind::Folder(folder),
                (true, true) => SourceKind::VolumeClone { home: Some(folder) },
                (true, false) => SourceKind::HostClone(folder),
            };
            let said = decide(&plan, Some(&paused)).unwrap_err().to_string();
            let on_host = from_url && !volume_clone;
            assert_eq!(
                said.contains("brood rebuild alpha --force"),
                on_host,
                "{said}"
            );
            assert_eq!(said.contains("remove its container"), !on_host, "{said}");
        }
    }

    // Verifies: SEC-host-access-asked-each-start SEC-url-sources-read-within-clone
    #[tokio::test]
    async fn a_start_by_folder_reads_a_clone_by_the_rules_of_one_alone() {
        let (home, env) = env_with_home("by-folder-rules");
        let root = cloned_into("by-folder-rules", IMAGE);
        let clone = std::fs::canonicalize(root.join("hello")).unwrap();
        let source = clone.display().to_string();
        let planned = async |from_url: &str, logins: &str, request: Request| {
            let backend = FakeBackend::default();
            let labels = [
                (NAME_LABEL, "hello"),
                (SOURCE_LABEL, &source),
                (FROM_URL_LABEL, from_url),
                (LOGINS_LABEL, logins),
            ];
            let summary = crate::ContainerSummary {
                id: "old".into(),
                labels: labels.map(|(k, v)| (k.to_string(), v.to_string())).into(),
                state: "exited".into(),
            };
            backend.containers.lock().unwrap().push(summary);
            let up = || Ok(&backend);
            let plan = plan_source(up, &source, None, "1:1", &env, request.into(), &|_| {}).await;
            plan.map(|(_, plan)| plan)
        };
        // The container's logins carry over, and those the request names win.
        for had in [Logins::NONE, Logins::HOST] {
            let logins = had.to_string();
            let plan = planned("true", &logins, Request::default());
            let plan = plan.await.unwrap();
            assert!(plan.kind.from_url() && plan.choice == had, "{had}");
        }
        let asked = Request {
            logins: Some(Logins::NONE),
            ..Request::default()
        };
        let plan = planned("true", "host", asked).await.unwrap();
        assert_eq!(plan.choice, Logins::NONE);

        // A link leads to the Definition. What lies there is no Definition, so that reading it
        // would show.
        let outside = home.join("outside.json");
        std::fs::write(&outside, "SECRET").unwrap();
        let definition = clone.join(".devcontainer/devcontainer.json");
        std::fs::remove_file(&definition).unwrap();
        std::os::unix::fs::symlink(&outside, &definition).unwrap();
        let refused = planned("true", "host", Request::default())
            .await
            .unwrap_err();
        assert!(refused.to_string().contains("symbolic link"), "{refused}");
        // A local folder's Definition may be a link.
        std::fs::write(&outside, IMAGE).unwrap();
        let plan = planned("false", "host", Request::default()).await.unwrap();
        assert!(!plan.kind.from_url());

        // The Workspace named another origin: the way out is named.
        std::fs::remove_file(&definition).unwrap();
        std::fs::write(&definition, IMAGE).unwrap();
        let mark = clones::record(&env, URL, Some(&clone)).unwrap().unwrap();
        let config = format!(
            "[remote \"origin\"]\n\turl = https://example.com/other.git\n[brood]\n\tclone = {mark}\n"
        );
        std::fs::write(clone.join(".git/config"), config).unwrap();
        let refused = planned("true", "host", Request::default())
            .await
            .unwrap_err();
        let said = refused.to_string();
        for part in ["Set its origin back", "brood rm", "unasked"] {
            assert!(said.contains(part), "{part}: {said}");
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_clone_in_a_host_folder_gets_the_trusted_logins_by_its_mark() {
        let (home, env) = env_with_home("trusted-into");
        let root = cloned_into("trusted-into", IMAGE);
        let clone = root.join("hello");
        let mark = clones::record(&env, URL, Some(&clone)).unwrap().unwrap();
        let planned = async || {
            let backend = FakeBackend::default();
            let request = trusting(Logins::HOST);
            let into = Some(root.as_path());
            plan_url_with(&backend, URL, into, "1:1", &env, request, &|_| {})
                .await
                .unwrap()
        };
        assert_eq!(planned().await.choice, Logins::NONE);
        let config = clone.join(".git/config");
        let text = std::fs::read_to_string(&config).unwrap();
        std::fs::write(&config, format!("{text}[brood]\n\tclone = {mark}\n")).unwrap();
        assert_eq!(planned().await.choice, Logins::HOST);
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_mark_borrowed_from_another_clone_by_a_link_or_a_copy_gives_no_login() {
        let (home, env) = env_with_home("borrowed");
        let trusted = home.join("work/hello");
        std::fs::create_dir_all(trusted.join(".git")).unwrap();
        let mark = clones::record(&env, URL, Some(&trusted)).unwrap().unwrap();
        let config = format!("[brood]\n\tclone = {mark}\n[remote \"origin\"]\n\turl = {URL}\n");
        std::fs::write(trusted.join(".git/config"), &config).unwrap();
        let root = cloned_into("borrowed", IMAGE);
        let planned = async || {
            let backend = FakeBackend::default();
            let into = Some(root.as_path());
            let request = trusting(Logins::HOST);
            plan_url_with(&backend, URL, into, "1:1", &env, request, &|_| {}).await
        };
        let git = root.join("hello/.git");
        std::fs::write(git.join("config"), &config).unwrap();
        assert_eq!(planned().await.unwrap().choice, Logins::NONE);
        std::fs::remove_dir_all(&git).unwrap();
        std::os::unix::fs::symlink(trusted.join(".git"), &git).unwrap();
        let error = planned().await.unwrap_err().to_string();
        assert!(error.contains("is a symbolic link"), "{error}");
        // In the volume the mark of a clone on the host counts no more than there.
        let backend = volume_with_definition(false);
        set_clone(&backend, URL, Some(&mark));
        let request = trusting(Logins::HOST);
        let plan = plan_url_with(&backend, URL, None, "1:1", &env, request, &|_| {});
        assert_eq!(plan.await.unwrap().choice, Logins::NONE);
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen SEC-host-ports-allowed-per-start
    #[tokio::test]
    async fn a_trusted_urls_workspace_reaches_no_port_and_no_display_of_the_host_by_its_entry() {
        let (home, env) = env_with_home("trusted-ports");
        // Its entry allows no host port: the start is refused as any Git URL's is.
        let backend = volume_with(
            r#"{ "image": "debian", "customizations": { "brood": { "hostPorts": [9222] } } }"#,
        );
        let up = start(
            || Ok(&backend),
            URL,
            None,
            "1:1",
            &env,
            trusting(Logins::HOST),
            &|_| {},
        );
        let error = up.await.expect_err("started");
        assert!(
            matches!(&error, CoreError::HostPorts { ports, .. } if ports == &[9222]),
            "{error}"
        );
        let backend = volume_with(
            r#"{ "image": "debian", "customizations": { "brood": { "display": true } } }"#,
        );
        let phases = phases_of(&backend, URL, &env, trusting(Logins::HOST)).await;
        let named = |text: &str| phases.iter().any(|(_, d)| d.contains(text));
        assert!(named("the logins of the host"), "{phases:?}");
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(created.labels[LOGINS_LABEL], "host");
        assert!(
            !created.labels.contains_key(crate::labels::DISPLAY_LABEL),
            "{:?}",
            created.labels
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: API-daemon-exposes-app-ports G-26
    #[tokio::test]
    async fn a_new_git_urls_workspace_exposes_only_with_allow_exposure_and_says_so() {
        let (home, env) = env_with_home("exposure-url");
        let definition = r#"{ "image": "debian", "appPort": ["0.0.0.0:4320:4320", 3000] }"#;
        for allow in [false, true] {
            let backend = volume_with(definition);
            let request = Request {
                allow_exposure: allow,
                ..Request::default()
            };
            let phases = phases_of(&backend, URL, &env, request).await;
            let told = phases
                .iter()
                .any(|(k, d)| *k == "not-applied" && d.contains("--allow-exposure"));
            assert_eq!(told, !allow, "{phases:?}");
            let created = backend.created.lock().unwrap().last().unwrap().clone();
            assert_eq!(
                created.labels.get(EXPOSED_LABEL).map(String::as_str),
                allow.then_some("0.0.0.0:4320"),
                "{allow}"
            );
            // The port itself is forwarded either way, on the loopback without the permission.
            assert_eq!(created.labels[APP_PORTS_LABEL], "4320:4320,3000:3000");
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_git_urls_definition_mounts_no_other_clone() {
        let (home, env) = env_with_home("other-clones");
        // The clones lie outside the home, which no mount reaches
        // (SEC-home-via-workspace-and-logins).
        let outside = home.with_file_name(format!("{}-out", home.file_name().unwrap().display()));
        let _ = std::fs::remove_dir_all(&outside);
        let src = outside.join("src");
        for name in ["hello", "other"] {
            std::fs::create_dir_all(src.join(name)).unwrap();
        }
        clones::record(
            &env,
            "https://example.com/a/other",
            Some(&src.join("other")),
        )
        .unwrap();
        let store = outside.join("volumes/dc-projects/_data");
        let refused = async |mount: &str, logins: Option<Logins>| {
            let backend = FakeBackend {
                volumes: vec![("dc-projects".into(), store.display().to_string())],
                ..volume_with(&format!(
                    r#"{{ "image": "debian", "mounts": [ "{mount}" ] }}"#
                ))
            };
            let request = Settled {
                request: Request {
                    logins,
                    ..Request::default()
                },
                filled: Filled {
                    clones_in: Some(outside.join("later")),
                    ..Filled::default()
                },
            };
            refused_with_all_allowed(&backend, None, &env, request).await
        };
        let volume = "source=dc-projects,target=/all,type=volume";
        for logins in [None, Some(Logins::HOST)] {
            let error = refused(volume, logins).await.unwrap();
            assert!(error.contains("other repositories' clones"), "{error}");
        }
        for folder in [
            src.join("other"),
            src.join("other/deep"),
            src.clone(),
            store.clone(),
            outside.join("volumes"),
            outside.join("later"),
            outside.join("later/any"),
        ] {
            let mount = format!("source={},target=/f,type=bind", folder.display());
            // Whatever the logins: the host's give no folder of clones outside the home.
            for logins in [None, Some(Logins::HOST)] {
                let error = refused(&mount, logins).await.unwrap();
                assert!(error.contains("other repositories' clones"), "{error}");
            }
        }
        let free = format!("source={},target=/f,type=bind", src.join("free").display());
        assert_eq!(refused(&free, None).await, None);
        assert_eq!(
            refused("source=cache,target=/f,type=volume", None).await,
            None
        );
        // In a host folder, the own clone and what lies in it pass, and the folder around it does
        // not, though no other clone lies there yet.
        for (source, passes) in [
            ("${localWorkspaceFolder}/data", true),
            ("${localWorkspaceFolder}/..", false),
        ] {
            let root = cloned_into(
                "around-the-clone",
                &format!(
                    r#"{{ "image": "debian", "mounts": [ "source={source},target=/f,type=bind" ] }}"#
                ),
            );
            let backend = FakeBackend::default();
            let request = Request::default();
            let into = Some(root.as_path());
            let refused = refused_with_all_allowed(&backend, into, &env, request).await;
            assert_eq!(refused.is_none(), passes, "{source}: {refused:?}");
        }
        // A container made before keeps its mounts and starts.
        let mut plan = plan(&folder("made-before", "alpha", IMAGE), &env).unwrap();
        plan.reaches_clones = Some("why".into());
        assert!(decide(&plan, None).is_err());
        let made = existing(Path::new(&plan.source), "exited");
        assert!(decide(&plan, Some(&made)).is_ok());
        // A Feature's mount counts too, and the own clone's alone passes.
        let of = |subpath: Option<&str>| crate::Mount {
            kind: crate::MountKind::Volume,
            source: Some(git::VOLUME.into()),
            target: "/w".into(),
            read_only: false,
            subpath: subpath.map(String::from),
            tmpfs: Default::default(),
        };
        assert!(crate::mount_rules::features(&[of(Some("hello"))], Some("hello")).is_ok());
        for (mount, own) in [
            (of(None), Some("hello")),
            (of(Some("other")), Some("hello")),
            (of(Some("hello/link")), Some("hello")),
            (of(None), None),
        ] {
            assert!(crate::mount_rules::features(&[mount], own).is_err());
        }
        let _ = std::fs::remove_dir_all(&outside);
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen SEC-home-via-workspace-and-logins
    #[tokio::test]
    async fn a_git_urls_bind_that_reaches_a_login_is_refused_as_a_mount_of_the_home_by_any_choice()
    {
        let home = no_env("HOME").unwrap();
        for source in [
            "${localEnv:HOME}".to_string(),
            "${localEnv:HOME}/.claude/projects".to_string(),
            "${localEnv:HOME}/.config/gh/hosts".to_string(),
        ] {
            let definition = format!(
                r#"{{ "image": "debian", "mounts": [ "source={source},target=/h,type=bind" ] }}"#
            );
            let backend = volume_with(&definition);
            let error = start(
                || Ok(&backend),
                URL,
                None,
                "1000:1000",
                &no_env,
                Request::default(),
                &|_| {},
            )
            .await
            .unwrap_err()
            .to_string();
            // No choice of logins lifts it, so the refusal offers none.
            let home_said =
                |e: &str| e.contains("lies in the home") || e.contains("holds the home");
            assert!(home_said(&error), "{source}: {error}");
            assert!(!error.contains("--logins host"), "{source}: {error}");
            assert!(error.contains("→ /h"), "{error}");
            let shared = Request {
                logins: Some(Logins::HOST),
                ..Request::default()
            };
            // Nor do the host's logins.
            let backend = volume_with(&definition);
            let refused = refused_with_all_allowed(&backend, None, &no_env, shared).await;
            let refused = refused.unwrap_or_else(|| panic!("{source} started"));
            assert!(home_said(&refused), "{source}: {refused}");
        }
        // A bind elsewhere on the host asks for no login.
        let other = format!(
            r#"{{ "image": "debian", "mounts": [ "source={}/elsewhere,target=/h,type=bind" ] }}"#,
            std::path::Path::new(&home).parent().unwrap().display()
        );
        let backend = volume_with(&other);
        let request = Request::default();
        let refused = refused_with_all_allowed(&backend, None, &no_env, request).await;
        assert_eq!(refused, None);
    }

    /// Starts `URL` as `request` asks, and once more with every path and variable of the host
    /// allowed that the first start names; the refusal left, where there is one.
    async fn refused_with_all_allowed(
        backend: &FakeBackend,
        into: Option<&Path>,
        env: &(dyn Fn(&str) -> Option<String> + Sync),
        request: impl Into<Settled>,
    ) -> Option<String> {
        let mut request: Settled = request.into();
        for _ in 0..2 {
            let asked = request.clone();
            let started = start(|| Ok(backend), URL, into, "1:1", env, asked, &|_| {});
            match started.await {
                Ok(_) => return None,
                Err(CoreError::HostAccess(access)) => {
                    request.request.allowed = Allowed {
                        paths: access.paths.into_keys().collect(),
                        env: access.env,
                    };
                }
                Err(other) => return Some(other.to_string()),
            }
        }
        panic!("the start names more once it allows what it named");
    }

    /// Starts the clone of `definition` in the volume, with `env`, sharing the logins where
    /// `share` asks for it, and all else it reaches allowed; the refusal where there is one.
    async fn start_url(
        definition: &str,
        env: &(dyn Fn(&str) -> Option<String> + Sync),
        share: bool,
    ) -> Option<String> {
        let backend = volume_with(definition);
        let request = Request {
            logins: share.then_some(Logins::HOST),
            ..Request::default()
        };
        refused_with_all_allowed(&backend, None, env, request).await
    }

    // Verifies: SEC-logins-host-or-none-chosen SEC-home-via-workspace-and-logins G-30
    #[tokio::test]
    async fn a_git_urls_own_mount_of_a_login_is_left_out_by_any_form_and_named() {
        let (home, env) = env_with_home("left-out");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::os::unix::fs::symlink(home.join(".claude"), home.join("link")).unwrap();
        for (kind, source) in [
            ("bind", "${localEnv:HOME}/.claude"),
            ("bind", "${localEnv:HOME}/nope/../.claude/"),
            ("bind", "${localEnv:HOME}/link"),
            ("volume", "${localEnv:HOME}/.claude"),
            ("bind", "${localEnv:HOME}/.config/gh"),
        ] {
            let backend = volume_with(&format!(
                r#"{{ "image": "debian", "mounts": [ "source={source},target=/h,type={kind}" ] }}"#
            ));
            let phases = phases_of(&backend, URL, &env, Request::default()).await;
            let created = backend.created.lock().unwrap().last().unwrap().clone();
            // Claude Code's own volume of the Workspace lies at its place instead
            // (OPS-claude-data-kept-per-workspace §2, §8).
            assert!(
                created.mounts.iter().all(|m| m.target != "/h"
                    || (m.kind == MountKind::Volume
                        && m.source.as_deref() == Some("brood-claude-hello"))),
                "{source}: {:?}",
                created.mounts
            );
            assert!(
                phases
                    .iter()
                    .any(|(k, d)| *k == "logins-replaced" && d.contains("→ /h")),
                "{source}: {phases:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen SEC-home-via-workspace-and-logins
    #[tokio::test]
    async fn a_git_urls_mount_reaches_no_login_by_any_form() {
        let home = std::path::PathBuf::from(no_env("HOME").unwrap());
        std::fs::create_dir_all(&home).unwrap();
        let link = home
            .parent()
            .unwrap()
            .join(format!("brood-ws-link-{}", std::process::id()));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&home, &link).unwrap();
        let link = link.display();
        for definition in [
            r#"{ "image": "debian", "workspaceFolder": "/w",
                 "workspaceMount": "source=${localEnv:HOME},target=/w,type=bind" }"#
                .to_string(),
            r#"{ "image": "debian", "mounts": [
                 { "type": "bind", "source": "${localEnv:HOME}/.claude/x", "target": "/c" } ] }"#
                .to_string(),
            format!(
                r#"{{ "image": "debian", "mounts": [ "source={link},target=/l,type=bind" ] }}"#
            ),
            r#"{ "image": "debian", "mounts": [
                 "source=${localEnv:HOME}/nope/../.claude/x,target=/n,type=bind" ] }"#
                .to_string(),
        ] {
            // The home refuses it, whatever the logins (SEC-home-via-workspace-and-logins §6).
            for share in [false, true] {
                let error = start_url(&definition, &no_env, share).await;
                let error = error.unwrap_or_else(|| panic!("started {definition}"));
                assert!(error.contains("lies in the home"), "{definition}: {error}");
            }
        }
        // A source no absolute path names is refused, the engine's view of it being unknown.
        let relative =
            r#"{ "image": "debian", "mounts": [ "source=.claude,target=/r,type=bind" ] }"#;
        let error = start_url(relative, &no_env, false).await.unwrap();
        assert!(error.contains("no absolute host path"), "{error}");
        // Without HOME the home cannot be told, so every bind from the host is refused.
        let bind = r#"{ "image": "debian", "mounts": [ "source=/srv/data,target=/d,type=bind" ] }"#;
        let error = start_url(bind, &|_| None, false).await.unwrap();
        assert!(error.contains("HOME is not set"), "{error}");
        // A login folder the host names outside the home is kept out as well, by any choice.
        let elsewhere = |name: &str| match name {
            "CLAUDE_CONFIG_DIR" => Some("/data/claude".to_string()),
            other => no_env(other),
        };
        let inside = r#"{ "image": "debian", "mounts": [ "source=/data/claude/projects,target=/p,type=bind" ] }"#;
        for share in [false, true] {
            let error = start_url(inside, &elsewhere, share).await.unwrap();
            assert!(error.contains("a login's (/data/claude)"), "{error}");
        }
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_git_urls_definition_reads_no_login_variable_of_the_host_without_the_request() {
        let env = |name: &str| match name {
            "GH_TOKEN" => Some("ghp_secret".to_string()),
            other => no_env(other),
        };
        for property in [
            r#""containerEnv": { "T": "${localEnv:GH_TOKEN}" }"#,
            r#""remoteEnv": { "T": "x${localEnv:GH_TOKEN:none}" }"#,
        ] {
            let definition = format!(r#"{{ "image": "debian", {property} }}"#);
            let error = start_url(&definition, &env, false).await.unwrap();
            assert!(
                error.contains("${localEnv:GH_TOKEN}") && error.contains("--logins host"),
                "{error}"
            );
            assert!(start_url(&definition, &env, true).await.is_none());
        }
        // Another variable of the host asks for no login.
        let other = r#"{ "image": "debian", "containerEnv": { "T": "${localEnv:LANG}" } }"#;
        assert!(start_url(other, &env, false).await.is_none());
        // A local folder reads them as before.
        let source = folder(
            "login-variables",
            "alpha",
            r#"{ "image": "debian", "containerEnv": { "T": "${localEnv:GH_TOKEN}" } }"#,
        );
        on_github(&source);
        assert!(plan(&source, &env).is_ok());
    }

    /// A host folder for `--into` that holds a clone of `URL` with `definition`.
    fn cloned_into(case: &str, definition: &str) -> PathBuf {
        let clone = folder(case, "hello", definition);
        std::fs::create_dir_all(clone.join(".git")).unwrap();
        std::fs::write(
            clone.join(".git/config"),
            format!("[remote \"origin\"]\n\turl = {URL}\n"),
        )
        .unwrap();
        clone.parent().unwrap().to_path_buf()
    }

    /// A `GH_CONFIG_DIR` of `<outside>/l/..`, `l` a link to `<home>/gh/l`. Its text names
    /// `<outside>/hosts.yml`, the kernel `<home>/gh/hosts.yml`, so its mount passes as Brood's own
    /// by neither: only the check before the create refuses it
    /// (SEC-home-via-workspace-and-logins §2, §4).
    pub(crate) fn gh_config_through_a_link(home: &Path, case: &str) -> String {
        let outside =
            std::env::temp_dir().join(format!("brood-ws-gh-outside-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(&outside).unwrap();
        let inside = home.join("gh/l");
        std::fs::create_dir_all(&inside).unwrap();
        std::os::unix::fs::symlink(&inside, outside.join("l")).unwrap();
        outside.join("l/..").display().to_string()
    }

    /// `env` with `GH_CONFIG_DIR` set to `gh`.
    fn with_gh_config(
        env: impl Fn(&str) -> Option<String> + Sync,
        gh: String,
    ) -> impl Fn(&str) -> Option<String> + Sync {
        move |name: &str| match name {
            "GH_CONFIG_DIR" => Some(gh.clone()),
            name => env(name),
        }
    }

    /// Asserts that `result` is the refusal of the new container of `name` before its create, and
    /// that the engine created no container of that Workspace: a clone's helpers are none.
    fn refused_before_the_create(result: Result<Up, CoreError>, backend: &FakeBackend, name: &str) {
        let error = result.unwrap_err().to_string();
        let said = format!("the new container of '{name}' would bind");
        assert!(error.contains(&said), "{error}");
        assert!(
            !created_of(backend, name),
            "{:?}",
            backend.calls.lock().unwrap()
        );
    }

    /// Whether the engine created a container of the Workspace `name`.
    fn created_of(backend: &FakeBackend, name: &str) -> bool {
        let created = backend.created.lock().unwrap();
        created
            .iter()
            .any(|spec| spec.labels.get(NAME_LABEL).map(String::as_str) == Some(name))
    }

    fn gh_asked() -> Request {
        Request {
            logins: Some(Logins::parse("host:gh").unwrap()),
            ..Request::default()
        }
    }

    // Verifies: SEC-home-via-workspace-and-logins
    #[tokio::test]
    async fn a_local_folders_login_mount_that_passes_by_one_reading_is_refused_before_the_create() {
        let (home, env) = env_with_home("gh-link-folder");
        let env = with_gh_config(env, gh_config_through_a_link(&home, "folder"));
        let alpha = folder("gh-link-folder", "alpha", IMAGE);
        let backend = FakeBackend::default();
        let source = alpha.display().to_string();
        let up = || Ok(&backend);
        let result = start(up, &source, None, "1:1", &env, gh_asked(), &|_| {}).await;
        refused_before_the_create(result, &backend, "alpha");
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-home-via-workspace-and-logins
    #[tokio::test]
    async fn a_volume_clones_login_mount_that_passes_by_one_reading_is_refused_before_the_create() {
        let (home, env) = env_with_home("gh-link-volume");
        let env = with_gh_config(env, gh_config_through_a_link(&home, "volume"));
        let backend = volume_with_definition(false);
        let up = || Ok(&backend);
        let result = start(up, URL, None, "1:1", &env, gh_asked(), &|_| {}).await;
        refused_before_the_create(result, &backend, "hello");
        let _ = std::fs::remove_dir_all(&home);
    }

    /// The clone of `URL` in `root`, recorded and marked, so that a start trusts it with `logins`.
    fn trusted_clone(root: &Path, env: &dyn Fn(&str) -> Option<String>) {
        let clone = root.join("hello");
        let mark = clones::record(env, URL, Some(&clone)).unwrap().unwrap();
        let config = clone.join(".git/config");
        let text = std::fs::read_to_string(&config).unwrap();
        std::fs::write(&config, format!("{text}[brood]\n\tclone = {mark}\n")).unwrap();
    }

    // Verifies: SEC-home-via-workspace-and-logins
    #[tokio::test]
    async fn a_host_clones_login_mount_that_passes_by_one_reading_is_refused_before_the_create() {
        let (home, env) = env_with_home("gh-link-into");
        let env = with_gh_config(env, gh_config_through_a_link(&home, "into"));
        let root = cloned_into("gh-link-into", IMAGE);
        trusted_clone(&root, &env);
        let backend = FakeBackend::default();
        let up = || Ok(&backend);
        let request = trusting(Logins::parse("host:gh").unwrap());
        let result = start(up, URL, Some(&root), "1:1", &env, request, &|_| {}).await;
        refused_before_the_create(result, &backend, "hello");
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-home-via-workspace-and-logins SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_host_clones_login_folder_in_another_clone_is_refused_at_its_check() {
        let (home, env) = env_with_home("login-in-clone");
        // `CLAUDE_CONFIG_DIR` lies in another recorded clone.
        let other = home.join("other");
        std::fs::create_dir_all(other.join(".git")).unwrap();
        let other_url = "https://example.com/team/other.git";
        clones::record(&env, other_url, Some(&other)).unwrap();
        std::fs::create_dir_all(other.join("claude")).unwrap();
        let claude = other.join("claude").display().to_string();
        let env = move |name: &str| match name {
            "CLAUDE_CONFIG_DIR" => Some(claude.clone()),
            name => env(name),
        };
        let root = cloned_into("login-in-clone", IMAGE);
        trusted_clone(&root, &env);
        let backend = FakeBackend::default();
        let up = || Ok(&backend);
        let request = trusting(Logins::parse("host:claude").unwrap());
        let result = start(up, URL, Some(&root), "1:1", &env, request, &|_| {}).await;
        let error = result.unwrap_err().to_string();
        let said = "reaches the place of other repositories' clones";
        assert!(error.contains(said), "{error}");
        assert!(
            !created_of(&backend, "hello"),
            "{:?}",
            backend.calls.lock().unwrap()
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-engine-socket-kept-out Q-1
    #[tokio::test]
    async fn a_folder_that_holds_the_engines_socket_is_refused_for_every_source() {
        let run = std::env::temp_dir().join(format!("brood-ws-engine-run-{}", std::process::id()));
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(run.join("engine.sock"), "").unwrap();
        let socket = format!("unix://{}/engine.sock", run.display());
        let env = move |name: &str| match name {
            "DOCKER_HOST" => Some(socket.clone()),
            other => no_env(other),
        };
        let definition = format!(
            r#"{{ "image": "debian", "mounts": [ "source={},target=/var/run/docker.sock,type=bind" ] }}"#,
            run.display()
        );
        for share in [false, true] {
            let error = start_url(&definition, &env, share).await.unwrap();
            assert!(error.contains("container engine's socket"), "{error}");
        }
        let source = folder("socket", "alpha", &definition);
        let error = plan(&source, &env).unwrap_err().to_string();
        assert!(error.contains("container engine's socket"), "{error}");
        let root = cloned_into("socket-into", &definition);
        let backend = FakeBackend::default();
        let error = plan_url(&backend, URL, Some(&root), "1000:1000", &env)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("container engine's socket"), "{error}");
    }

    // Verifies: SEC-home-via-workspace-and-logins
    #[tokio::test]
    async fn a_container_that_binds_the_home_is_refused_from_every_source_until_rebuilt() {
        let (home, env) = env_with_home("held");
        let home = std::fs::canonicalize(home).unwrap();
        let gh = home.join(".config/gh");
        let at = |path: &Path, target: &str| (path.display().to_string(), target.to_string());
        // The home itself, an older brood's mount of gh's whole folder, and brood's own mounts of
        // today beside the Workspace folder, which pass.
        let held = at(&home, "/home/me");
        let whole_gh = at(&gh, "/brood/gh");
        let state = home.join(".local/state/brood");
        let own = [
            at(&home.join(".claude"), "/brood/claude"),
            at(&gh.join("hosts.yml"), "/brood/gh/hosts.yml"),
            at(&state.join("display/hello.xauth"), "/tmp/.brood-xauth"),
        ];
        // The state folder, and another Workspace's cookie in it.
        let states = at(&state, "/state");
        let other = at(&state.join("display/other.xauth"), "/tmp/.brood-xauth");
        // Claude Code's whole folder passes only for a container labelled `brood.claudeData`; an
        // older brood's, without it, is refused (OPS-claude-data-kept-per-workspace §12).
        for (case, binds, refused, unlabelled) in [
            (0, vec![held.clone()], Some(&held), false),
            (
                1,
                vec![own[0].clone(), whole_gh.clone()],
                Some(&whole_gh),
                false,
            ),
            (2, own.to_vec(), None, false),
            (
                3,
                vec![own[2].clone(), states.clone()],
                Some(&states),
                false,
            ),
            (4, vec![own[2].clone(), other.clone()], Some(&other), false),
            (5, vec![own[0].clone()], Some(&own[0]), true),
        ] {
            // The Workspaces created, and each start of one.
            let workspaces_made = |backend: &FakeBackend| {
                let created = backend.created.lock().unwrap();
                let made = created
                    .iter()
                    .filter(|c| c.labels.contains_key(NAME_LABEL))
                    .count();
                let containers = backend.containers.lock().unwrap();
                let ids = containers
                    .iter()
                    .filter(|c| c.labels.contains_key(NAME_LABEL));
                let ids: Vec<String> = ids.map(|c| format!("start {}", c.id)).collect();
                let calls = backend.calls.lock().unwrap();
                let started = calls.iter().filter(|call| ids.contains(call)).count();
                (made, started)
            };
            // Started once by `first`, then stopped with `binds` beside its own, and started again
            // by `second`.
            let again = async |mut backend: FakeBackend,
                               first: (&str, Option<&Path>),
                               second: (&str, Option<&Path>)| {
                let request = Request::default;
                let (source, into) = first;
                let up = start(
                    || Ok(&backend),
                    source,
                    into,
                    "1:1",
                    &env,
                    request(),
                    &|_| {},
                );
                up.await.unwrap();
                let made = backend.created.lock().unwrap().last().unwrap().clone();
                let mut kept: Vec<(String, String)> = made
                    .mounts
                    .iter()
                    .filter(|m| m.kind == MountKind::Bind)
                    .filter_map(|m| Some((m.source.clone()?, m.target.clone())))
                    .collect();
                // A container without Claude Code's login mounts its own volume, and never the
                // host's folder of Claude Code, which brood then refuses as no mount of its own.
                let withheld = made.mounts.iter().any(|m| {
                    m.kind == MountKind::Volume
                        && m.source
                            .as_deref()
                            .is_some_and(|s| s.starts_with("brood-claude-"))
                });
                let ours = |bind: &&(String, String)| unlabelled || !withheld || **bind != own[0];
                kept.extend(binds.iter().filter(ours).cloned());
                for c in backend.containers.lock().unwrap().iter_mut() {
                    // Stopped, so that a start that went on would start it.
                    c.state = "exited".into();
                }
                let mut labels = made.labels;
                if unlabelled {
                    labels.remove(crate::labels::CLAUDE_DATA_LABEL);
                }
                backend.info.labels = labels;
                backend.info.binds = kept;
                let before = workspaces_made(&backend);
                let calls = backend.calls.lock().unwrap().len();
                let up = start(
                    || Ok(&backend),
                    second.0,
                    second.1,
                    "1:1",
                    &env,
                    request(),
                    &|_| {},
                );
                let said = up.await.map(|up| up.name);
                if said.is_err() {
                    // Helpers of a clone may come and go, but nothing runs in the Workspace.
                    assert_eq!(workspaces_made(&backend), before, "{said:?}");
                    let calls = &backend.calls.lock().unwrap()[calls..];
                    assert!(!calls.iter().any(|c| c.starts_with("exec")), "{calls:?}");
                }
                said.map_err(|e| e.to_string())
            };
            let local = folder(&format!("held-{case}"), "hello", IMAGE);
            let local = local.display().to_string();
            let by_folder = again(FakeBackend::default(), (&local, None), (&local, None)).await;
            let volume = again(volume_with(IMAGE), (URL, None), (URL, None)).await;
            let root = cloned_into(&format!("held-into-{case}"), IMAGE);
            let into = (URL, Some(root.as_path()));
            let into = again(FakeBackend::default(), into, into).await;
            // A clone in a host folder, started again by its folder.
            let root = cloned_into(&format!("held-clone-{case}"), IMAGE);
            let clone = root.join("hello").display().to_string();
            let first = (URL, Some(root.as_path()));
            let by_clone = again(FakeBackend::default(), first, (&clone, None)).await;
            for said in [by_folder, volume, into, by_clone] {
                match refused {
                    Some((source, target)) => {
                        let said = said.unwrap_err();
                        for named in [
                            format!("{source} → {target}"),
                            "`brood rebuild hello`".to_string(),
                            "devcontainer.json".to_string(),
                        ] {
                            assert!(said.contains(&named), "{case}: {named}: {said}");
                        }
                        // Brood's own mounts are no mounts of the home's rule.
                        let others = own.iter().filter(|own| Some(*own) != refused);
                        for (own, _) in others {
                            assert!(!said.contains(&format!("{own} →")), "{said}");
                        }
                    }
                    None => assert_eq!(said.unwrap(), "hello", "{case}"),
                }
            }
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_container_whose_label_of_the_logins_brood_cannot_read_is_refused_from_every_source()
    {
        let (home, env) = env_with_home("unread-label");
        // One that is no choice, and one that names a profile of an older brood.
        for (case, unread, reason) in [
            (0, "Work!", "cannot be read"),
            (1, "host:claude,work:gh", "cannot be read"),
        ] {
            // The Workspaces created, and each start of one.
            let workspaces_made = |backend: &FakeBackend| {
                let created = backend.created.lock().unwrap();
                let made = created
                    .iter()
                    .filter(|c| c.labels.contains_key(NAME_LABEL))
                    .count();
                let containers = backend.containers.lock().unwrap();
                let ids = containers
                    .iter()
                    .filter(|c| c.labels.contains_key(NAME_LABEL));
                let ids: Vec<String> = ids.map(|c| format!("start {}", c.id)).collect();
                let calls = backend.calls.lock().unwrap();
                let started = calls.iter().filter(|call| ids.contains(call)).count();
                (made, started)
            };
            // Started once, then with the label of its container changed.
            let again = async |mut backend: FakeBackend, source: &str, into: Option<&Path>| {
                let request = Request::default;
                let first = start(
                    || Ok(&backend),
                    source,
                    into,
                    "1:1",
                    &env,
                    request(),
                    &|_| {},
                );
                first.await.unwrap();
                let mut labels = backend
                    .created
                    .lock()
                    .unwrap()
                    .last()
                    .unwrap()
                    .labels
                    .clone();
                labels.insert(LOGINS_LABEL.into(), unread.into());
                for c in backend.containers.lock().unwrap().iter_mut() {
                    c.labels = labels.clone();
                    // Stopped, so that a start that went on would start it.
                    c.state = "exited".into();
                }
                backend.info.labels = labels;
                let made = workspaces_made(&backend);
                let second = start(
                    || Ok(&backend),
                    source,
                    into,
                    "1:1",
                    &env,
                    request(),
                    &|_| {},
                );
                let said = second.await.map(|up| up.name);
                // Helpers of a clone may come and go, but no Workspace is created or started.
                assert_eq!(workspaces_made(&backend), made, "{said:?}");
                said.unwrap_err().to_string()
            };
            let local = folder(&format!("unread-label-{case}"), "hello", IMAGE);
            let local = local.display().to_string();
            let by_folder = again(FakeBackend::default(), &local, None).await;
            let volume = again(volume_with(IMAGE), URL, None).await;
            let root = cloned_into(&format!("unread-label-into-{case}"), IMAGE);
            let into = again(FakeBackend::default(), URL, Some(&root)).await;
            // A clone in a host folder, started again by its folder.
            let clone = root.join("hello").display().to_string();
            let backend = FakeBackend::default();
            let labels = [
                (NAME_LABEL, "hello"),
                (SOURCE_LABEL, clone.as_str()),
                (FROM_URL_LABEL, "true"),
                (LOGINS_LABEL, unread),
            ];
            backend
                .containers
                .lock()
                .unwrap()
                .push(crate::ContainerSummary {
                    id: "old".into(),
                    labels: labels.map(|(k, v)| (k.to_string(), v.to_string())).into(),
                    state: "exited".into(),
                });
            let planned = plan_source(
                || Ok(&backend),
                &clone,
                None,
                "1:1",
                &env,
                Settled::default(),
                &|_| {},
            );
            let clone = planned.await.map(|_| ()).unwrap_err().to_string();
            assert_eq!(
                *backend.calls.lock().unwrap(),
                Vec::<String>::new(),
                "{clone}"
            );
            for said in [by_folder, volume, into, clone] {
                assert!(
                    said.contains(LOGINS_LABEL) && said.contains(unread) && said.contains(reason),
                    "{said}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    // Verifies: SEC-home-via-workspace-and-logins OPS-programs-current-from-host-copies
    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_mount_of_the_home_is_refused_from_every_source_under_every_choice_of_logins() {
        let (home, home_env) = env_with_home("home-mounts");
        // Claude Code's folder and the cache of the copies lie outside the home here: the same
        // rule keeps them, before any choice of logins is judged
        // (OPS-programs-current-from-host-copies §6, SEC-home-via-workspace-and-logins §4).
        let outside = home.with_file_name(format!("{}-out", home.file_name().unwrap().display()));
        let (claude, cache) = (outside.join("claude"), outside.join("cache"));
        let vars = [
            ("CLAUDE_CONFIG_DIR", claude.display().to_string()),
            ("XDG_CACHE_HOME", cache.display().to_string()),
        ];
        let env = move |name: &str| {
            vars.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
                .or_else(|| home_env(name))
        };
        let (claude_below, copy) = (
            claude.join("projects").display().to_string(),
            cache.join("brood/claude").display().to_string(),
        );
        let sources = [
            "${localEnv:HOME}",
            "${localEnv:HOME}/bin",
            "${localEnv:HOME}/.local",
            "${localEnv:HOME}/.ssh",
            "${localEnv:HOME}/.m2",
            "${localEnv:HOME}/.gitconfig",
            "${localEnv:HOME}/.config/git",
            "/",
        ];
        let homes = home.parent().unwrap().display().to_string();
        let one = |text: &str| Logins::parse(text).unwrap();
        let choices = [
            Logins::HOST,
            Logins::NONE,
            one("host:claude"),
            one("host:gh"),
        ];
        let more = [homes.as_str(), claude_below.as_str(), copy.as_str()];
        for (n, source) in sources.iter().copied().chain(more).enumerate() {
            for (m, logins) in choices.iter().enumerate() {
                let definition = format!(
                    r#"{{ "image": "debian", "mounts": [ "source={source},target=/m,type=bind,readonly" ] }}"#
                );
                // Neither a path the start allows nor any choice of logins lifts it.
                let request = || Request {
                    logins: Some(logins.clone()),
                    allowed: Allowed {
                        paths: vec![home.clone(), PathBuf::from("/")],
                        env: Vec::new(),
                    },
                    ..Request::default()
                };
                let local = folder(&format!("home-mounts-{n}-{m}"), "hello", &definition);
                let empty = FakeBackend::default();
                let local = local.display().to_string();
                let planned = plan_source(
                    || Ok(&empty),
                    &local,
                    None,
                    "1:1",
                    &env,
                    request().into(),
                    &|_| {},
                );
                let local = planned.await.err().expect(source).to_string();
                let backend = volume_with(&definition);
                let planned = plan_source(
                    || Ok(&backend),
                    URL,
                    None,
                    "1:1",
                    &env,
                    request().into(),
                    &|_| {},
                );
                let volume = planned.await.err().expect(source).to_string();
                let root = cloned_into(&format!("home-mounts-into-{n}-{m}"), &definition);
                let empty = FakeBackend::default();
                let into = Some(root.as_path());
                let planned = plan_source(
                    || Ok(&empty),
                    URL,
                    into,
                    "1:1",
                    &env,
                    request().into(),
                    &|_| {},
                );
                let host = planned.await.err().expect(source).to_string();
                // Refused before the engine creates anything for the Workspace; the clone in the
                // volume made only the helper that cloned it.
                assert!(empty.created.lock().unwrap().is_empty(), "{source}");
                // No logins' refusal stands before it, whatever the choice. `/` holds the engine's
                // socket too on a host that has one, whose refusal comes first.
                let socket =
                    |said: &str| source == "/" && said.contains("container engine's socket");
                for said in [&local, &volume, &host] {
                    assert!(
                        said.contains("lies in the home")
                            || said.contains("holds the home")
                            || said.contains("meets brood's own folder or a login's")
                            || socket(said),
                        "{source} {logins}: {said}"
                    );
                }
            }
        }
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&outside);
    }

    // Verifies: SEC-logins-host-or-none-chosen SEC-engine-socket-kept-out
    #[tokio::test]
    async fn each_source_refuses_a_definition_with_the_same_message() {
        let (home, home_env) = env_with_home("same-refusal");
        // The engine's socket lies in a folder of its own, which a mount may not hold.
        let run = home.join("run");
        std::fs::create_dir(&run).unwrap();
        std::fs::write(run.join("engine.sock"), "").unwrap();
        let docker_host = format!("unix://{}/engine.sock", run.display());
        let env = move |name: &str| match name {
            "DOCKER_HOST" => Some(docker_host.clone()),
            other => home_env(other),
        };
        // A link that leads nowhere, which brood cannot follow, outside the home.
        let outside = home.with_file_name(format!("{}-out", home.file_name().unwrap().display()));
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(outside.join("nowhere"), outside.join("dangling")).unwrap();
        let named = r#""containerEnv": { "A=B": "x" }"#;
        let token = r#""remoteEnv": { "T": "${localEnv:GH_TOKEN}" }"#;
        let mount = r#""mounts": [ "source=${localEnv:HOME}/.config/gh/x,target=/gh,type=bind" ]"#;
        let socket = r#""mounts": [ "source=${localEnv:HOME}/run,target=/run/e,type=bind" ]"#;
        let unfollowed = format!(
            r#""mounts": [ "source={}/dangling/x,target=/d,type=bind" ]"#,
            outside.display()
        );
        let unfollowed = unfollowed.as_str();
        let (named_said, token_said) =
            ("is no variable name", "${localEnv:GH_TOKEN} reads a login");
        let (mount_said, socket_said) = ("lies in the home", "container engine's socket");
        // A Definition that two checks refuse is refused by the same one from every source.
        let cases = [
            (named.to_string(), named_said),
            (token.to_string(), token_said),
            (mount.to_string(), mount_said),
            (socket.to_string(), socket_said),
            (format!("{named}, {token}"), named_said),
            (format!("{token}, {named}"), named_said),
            (format!("{mount}, {named}"), named_said),
            (format!("{socket}, {token}"), socket_said),
            (format!("{unfollowed}, {named}"), named_said),
            (format!("{unfollowed}, {token}"), token_said),
        ];
        // The path of the Definition differs by source, and the rest of the message does not.
        let without_file = |error: CoreError| {
            let said = error.to_string();
            let words = said.split(' ');
            let words = words.map(|w| {
                if w.contains(".devcontainer") {
                    "<file>"
                } else {
                    w
                }
            });
            words.collect::<Vec<_>>().join(" ")
        };
        for (n, (property, said)) in cases.iter().enumerate() {
            let definition = format!(r#"{{ "image": "debian", {property} }}"#);
            let request = || Request {
                logins: Some(Logins::NONE),
                ..Request::default()
            };
            let local = folder(&format!("same-refusal-{n}"), "hello", &definition);
            let local = local.display().to_string();
            let empty = FakeBackend::default();
            let planned = plan_source(
                || Ok(&empty),
                &local,
                None,
                "1:1",
                &env,
                request().into(),
                &|_| {},
            );
            let local = without_file(planned.await.err().expect(property));
            let backend = volume_with(&definition);
            let planned = plan_source(
                || Ok(&backend),
                URL,
                None,
                "1:1",
                &env,
                request().into(),
                &|_| {},
            );
            let volume = without_file(planned.await.err().expect(property));
            let root = cloned_into(&format!("same-refusal-into-{n}"), &definition);
            let empty = FakeBackend::default();
            let into = Some(root.as_path());
            let planned = plan_source(
                || Ok(&empty),
                URL,
                into,
                "1:1",
                &env,
                request().into(),
                &|_| {},
            );
            let host = without_file(planned.await.err().expect(property));
            assert!(local.contains(said), "{property}: {local}");
            assert_eq!(local, volume, "{property}");
            assert_eq!(local, host, "{property}");
        }
        // A local folder is the user's own and follows no Git URL's bounds: only a clone's refuses
        // a path brood cannot follow.
        let definition = format!(r#"{{ "image": "debian", {unfollowed} }}"#);
        let backend = volume_with(&definition);
        let request = Settled::default;
        let planned = plan_source(|| Ok(&backend), URL, None, "1:1", &env, request(), &|_| {});
        let volume = without_file(planned.await.err().expect(unfollowed));
        let root = cloned_into("same-refusal-unfollowed", &definition);
        let empty = FakeBackend::default();
        let into = Some(root.as_path());
        let planned = plan_source(|| Ok(&empty), URL, into, "1:1", &env, request(), &|_| {});
        let host = without_file(planned.await.err().expect(unfollowed));
        assert!(volume.contains("which brood cannot follow"), "{volume}");
        assert_eq!(volume, host);
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&outside);
    }

    // Verifies: SEC-engine-socket-kept-out API-run-args-named-or-refused Q-1 G-9
    #[tokio::test]
    async fn a_definition_for_the_hosts_engine_starts_without_its_socket_from_every_source() {
        let run = std::env::temp_dir().join(format!("brood-ws-engine-own-{}", std::process::id()));
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(run.join("engine.sock"), "").unwrap();
        let socket = format!("{}/engine.sock", run.display());
        let host = format!("unix://{socket}");
        let env = move |name: &str| match name {
            "DOCKER_HOST" => Some(host.clone()),
            other => no_env(other),
        };
        let definition = format!(
            r#"{{ "image": "debian",
                 "containerEnv": {{ "DOCKER_HOST": "unix:///var/run/docker.sock" }},
                 "runArgs": [ "--security-opt", "label=disable" ],
                 "mounts": [ "source={socket},target=/var/run/docker.sock,type=bind",
                             "source=cache,target=/cache,type=volume" ] }}"#
        );
        let local = folder("engine-definition", "alpha", &definition);
        let root = cloned_into("engine-definition-into", &definition);
        for (source, into, backend) in [
            (local.to_str().unwrap(), None, FakeBackend::default()),
            (URL, None, volume_with(&definition)),
            (URL, Some(root.as_path()), FakeBackend::default()),
        ] {
            let notes = std::sync::Mutex::new(Vec::new());
            let progress = |p: Phase| {
                if let Phase::NotApplied(text) = p {
                    notes.lock().unwrap().push(text);
                }
            };
            start(
                || Ok(&backend),
                source,
                into,
                "1000:1000",
                &env,
                Request::default(),
                &progress,
            )
            .await
            .unwrap_or_else(|e| panic!("{source}: {e}"));
            let created = backend.created.lock().unwrap().last().unwrap().clone();
            let targets: Vec<_> = created.mounts.iter().map(|m| m.target.as_str()).collect();
            assert!(targets.contains(&"/cache"), "{source}: {targets:?}");
            assert!(
                !targets.contains(&"/var/run/docker.sock"),
                "{source}: {targets:?}"
            );
            // The Definition's variables stay as written, also the one that names the engine.
            assert!(
                created
                    .env
                    .contains(&"DOCKER_HOST=unix:///var/run/docker.sock".to_string()),
                "{source}: {:?}",
                created.env
            );
            // The engine reports no SELinux here, so nothing else asks for the option.
            assert!(created.security_opt.is_empty(), "{source}");
            let notes = notes.into_inner().unwrap();
            for part in [socket.as_str(), "--security-opt label=disable"] {
                assert_eq!(
                    notes.iter().filter(|n| n.contains(part)).count(),
                    1,
                    "{source}: {notes:?}"
                );
            }
        }
    }

    // Verifies: API-run-args-named-or-refused SEC-selinux-off-and-no-relabel
    #[tokio::test]
    async fn a_security_opt_is_named_and_not_applied_where_the_engine_reports_selinux() {
        let definition =
            r#"{ "image": "debian", "runArgs": [ "--security-opt", "seccomp=unconfined" ] }"#;
        let source = folder("security-opt-selinux", "alpha", definition);
        let backend = FakeBackend {
            selinux: true,
            ..FakeBackend::default()
        };
        let notes = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| {
            if let Phase::NotApplied(text) = p {
                notes.lock().unwrap().push(text);
            }
        };
        start(
            || Ok(&backend),
            source.to_str().unwrap(),
            None,
            "1000:1000",
            &no_env,
            Request::default(),
            &progress,
        )
        .await
        .unwrap();
        let notes = notes.into_inner().unwrap();
        assert!(
            notes
                .iter()
                .any(|n| n.contains("--security-opt seccomp=unconfined")),
            "{notes:?}"
        );
        // Only what Brood itself sets for the bind of the folder reaches the engine.
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(created.security_opt, ["label=disable"]);
    }

    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_clone_into_a_host_folder_has_the_logins_withheld_until_started_as_a_folder() {
        let root = cloned_into("into-logins", IMAGE);
        let backend = FakeBackend::default();
        let planned = plan_url(&backend, URL, Some(&root), "1000:1000", &no_env)
            .await
            .unwrap();
        assert!(planned.logins.withheld && planned.logins.mounts.is_empty());
        // Started as a folder, it gets Claude Code's login, and `gh`'s by a GitHub remote alone.
        let again = plan(&root.join("hello"), &no_env).unwrap();
        assert!(!again.logins.withheld && again.logins.mounts.len() == 1);
        on_github(&root.join("hello"));
        let again = plan(&root.join("hello"), &no_env).unwrap();
        assert!(!again.logins.withheld && again.logins.mounts.len() == 2);
    }

    #[tokio::test]
    async fn the_lockfile_of_a_clone_in_the_volume_pins_its_features_digest() {
        let backend = volume_with_definition(true);
        let gh = "ghcr.io/devcontainers/features/github-cli:1";
        let digest = format!("sha256:{}", "cd".repeat(32));
        {
            let mut files = backend.files.lock().unwrap();
            files.insert(
                "/target/hello/.devcontainer.json".into(),
                archive(
                    ".devcontainer.json",
                    &format!(r#"{{ "image": "debian", "features": {{ "{gh}": {{}} }} }}"#),
                ),
            );
            files.insert(
                "/target/hello/.devcontainer-lock.json".into(),
                archive(
                    ".devcontainer-lock.json",
                    &format!(
                        r#"{{ "features": {{ "{gh}": {{
                        "resolved": "ghcr.io/devcontainers/features/github-cli@{digest}" }} }} }}"#
                    ),
                ),
            );
        }
        let planned = plan_url(&backend, URL, None, "1000:1000", &no_env)
            .await
            .unwrap();
        assert_eq!(planned.definition.features[0].locked, Some(digest));
    }

    #[tokio::test]
    async fn a_git_url_is_cloned_into_the_volume_and_mounts_only_its_subfolder() {
        let backend = volume_with_definition(false);
        let planned = plan_url(&backend, URL, None, "1000:1000", &no_env)
            .await
            .unwrap();
        assert_eq!(planned.name, "hello");
        assert_eq!(planned.source, URL);
        assert!(planned.kind.in_volume());
        let helper = backend.created.lock().unwrap()[1].clone();
        assert_eq!(helper.image, git::HELPER_IMAGE);
        let (section, key) = clones::MARK;
        let config = &helper.entrypoint[3];
        let mark = config.strip_prefix(&format!("{section}.{key}=")).unwrap();
        assert!(mark.len() == 32 && mark.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(helper.entrypoint[..3], ["git", "clone", "--config"]);
        assert_eq!(helper.entrypoint[4..], ["--", URL, "hello"]);
        assert_eq!(helper.user.as_deref(), Some("0"));
        assert_eq!(helper.mounts[0].source.as_deref(), Some(git::VOLUME));
        assert!(
            backend
                .calls
                .lock()
                .unwrap()
                .contains(&"volume dc-projects".to_string())
        );

        let up = up(&backend, planned).await.unwrap();
        assert_eq!(up.folder, "/workspaces/hello");
        let workspace = backend.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(workspace.labels[SOURCE_LABEL], URL);
        let mount = &workspace.mounts[0];
        assert_eq!(mount.kind, crate::MountKind::Volume);
        assert_eq!(mount.subpath.as_deref(), Some("hello"));
        assert_eq!(mount.target, "/workspaces/hello");
        // The fresh clone goes to the remote user, as root; so does the volume of Claude Code's
        // data of a Workspace without that login (OPS-claude-data-kept-per-workspace §8).
        let runs = backend.runs.lock().unwrap().clone();
        assert_eq!(runs.len(), 2);
        assert_eq!(
            runs[0].0,
            ["chown", "-R", "-h", "vscode:", "/workspaces/hello"]
        );
        assert_eq!(runs[0].1.as_deref(), Some("0"));
        assert_eq!(runs[1].0, ["chown", "-R", "-h", "vscode:", "/brood/claude"]);
        // Every helper is removed.
        let calls = backend.calls.lock().unwrap().clone();
        for id in ["new0", "new1", "new2"] {
            assert!(calls.contains(&format!("remove {id}")), "{id}: {calls:?}");
        }
    }

    #[tokio::test]
    async fn a_clone_in_the_volume_is_reused_without_a_second_clone() {
        let backend = volume_with_definition(true);
        let planned = plan_url(&backend, URL, None, "1000:1000", &no_env)
            .await
            .unwrap();
        assert!(
            !backend
                .calls
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.starts_with("wait")),
            "a helper ran git"
        );
        // A new container gets the clone for its user, whoever cloned it, and its volume of
        // Claude Code's data (OPS-claude-data-kept-per-workspace §8).
        up(&backend, planned).await.unwrap();
        let runs = backend.runs.lock().unwrap().clone();
        let given: Vec<&str> = runs.iter().map(|r| r.0.last().unwrap().as_str()).collect();
        assert_eq!(given, ["/workspaces/hello", "/brood/claude"]);
    }

    #[tokio::test]
    async fn a_url_that_does_not_clone_fails_with_gits_message() {
        let mut backend = volume_with_definition(false);
        backend.log = "fatal: repository 'https://example.com/team/hello.git/' not found\n".into();
        backend.exits.lock().unwrap().push_back(128);
        let error = plan_url(&backend, URL, None, "1000:1000", &no_env)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("git could not clone"), "{error}");
        assert!(error.contains("not found"), "{error}");
        assert!(
            backend
                .created
                .lock()
                .unwrap()
                .iter()
                .all(|s| s.image == git::HELPER_IMAGE)
        );
    }

    #[tokio::test]
    async fn a_url_whose_name_another_source_holds_is_refused_before_cloning() {
        let backend = FakeBackend::with(&[("abcdef", "hello", "/src/hello")]);
        let error = plan_url(&backend, URL, None, "1000:1000", &no_env)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("'hello' already exists, from /src/hello"),
            "{error}"
        );
        assert!(backend.calls.lock().unwrap().is_empty());
    }

    // Verifies: ARC-workspace-paths-and-clone-targets ARC-start-removal-steps-shared
    #[tokio::test]
    async fn the_folder_and_the_name_a_start_records_are_those_named_gives_per_source() {
        use crate::start_steps::{Source, named};
        let real = folder("named-per-source", "real", IMAGE);
        let root = real.parent().unwrap().to_path_buf();
        // A local folder through a link.
        let link = root.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let planned = plan(&link, &no_env).unwrap();
        let preview = named(Source::Folder(&link));
        assert_eq!(
            preview.folder.unwrap(),
            Some(PathBuf::from(&planned.source))
        );
        assert_eq!(preview.name.unwrap(), planned.name);
        // A Git URL into the volume, which records the URL.
        let backend = volume_with_definition(false);
        let planned = plan_url(&backend, URL, None, "1000:1000", &no_env)
            .await
            .unwrap();
        let preview = named(Source::Url {
            url: URL,
            into: None,
        });
        assert_eq!(planned.source, URL);
        assert_eq!(preview.folder.unwrap(), None);
        assert_eq!(preview.name.unwrap(), planned.name);
        // A Git URL into a host folder through a link, whose clone was made before.
        let into = root.join("into");
        std::fs::create_dir_all(into.join("hello/.git")).unwrap();
        std::fs::write(into.join("hello/.devcontainer.json"), IMAGE).unwrap();
        let config = format!("[remote \"origin\"]\n\turl = {URL}\n");
        std::fs::write(into.join("hello/.git/config"), config).unwrap();
        let linked = root.join("into-link");
        std::os::unix::fs::symlink(&into, &linked).unwrap();
        let backend = FakeBackend {
            rootful: true,
            ..Default::default()
        };
        let planned = plan_url(&backend, URL, Some(&linked), "1000:1000", &no_env)
            .await
            .unwrap();
        let preview = named(Source::Url {
            url: URL,
            into: Some(&linked),
        });
        assert_eq!(preview.into, Some(std::fs::canonicalize(&into).unwrap()));
        assert_eq!(
            preview.folder.unwrap(),
            Some(PathBuf::from(&planned.source))
        );
        assert_eq!(preview.name.unwrap(), planned.name);
    }

    // Verifies: ARC-workspace-paths-and-clone-targets API-host-folder-reads-bounded
    #[test]
    fn a_folder_named_by_its_text_keeps_the_name_of_its_link_and_has_no_folder() {
        use crate::start_steps::{Source, named};
        let real = folder("named-by-text", "real", IMAGE);
        let link = real.parent().unwrap().join("link");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let named = named(Source::Text(&link));
        assert_eq!(named.name.unwrap(), "link");
        assert_eq!(named.folder.unwrap(), None);
        assert_eq!(named.into, None);
    }

    #[tokio::test]
    async fn a_clone_into_a_host_folder_runs_as_the_host_user_and_starts_as_a_folder() {
        let root = folder("into-host-user", "unused", IMAGE)
            .parent()
            .unwrap()
            .join("into");
        // The clone exists already, so no helper runs; it starts as a local folder.
        std::fs::create_dir_all(root.join("hello/.git")).unwrap();
        std::fs::write(root.join("hello/.devcontainer.json"), IMAGE).unwrap();
        std::fs::write(
            root.join("hello/.git/config"),
            format!("[remote \"origin\"]\n\turl = {URL}\n"),
        )
        .unwrap();
        let backend = FakeBackend {
            rootful: true,
            ..Default::default()
        };
        let planned = plan_url(&backend, URL, Some(&root), "1000:1000", &no_env)
            .await
            .unwrap();
        let folder = std::fs::canonicalize(root.join("hello")).unwrap();
        assert_eq!(planned.source, folder.display().to_string());
        assert_eq!(
            planned.definition.workspace_mount.kind,
            crate::MountKind::Bind
        );
        assert!(backend.created.lock().unwrap().is_empty());

        // A fresh one is cloned by a helper running as the host's user.
        std::fs::remove_dir_all(root.join("hello")).unwrap();
        let error = plan_url(&backend, URL, Some(&root), "1000:1000", &no_env).await;
        // The fake's helper writes nothing, so the clone has no Definition to read.
        assert!(error.is_err());
        let helper = backend.created.lock().unwrap()[0].clone();
        assert_eq!(helper.user.as_deref(), Some("1000:1000"));
        assert_eq!(helper.mounts[0].kind, crate::MountKind::Bind);
    }

    #[tokio::test]
    async fn a_clone_of_another_origin_is_refused_naming_both() {
        let backend = volume_with_definition(true);
        let other = "https://example.com/elsewhere/hello.git";
        let error = plan_url(&backend, other, None, "1000:1000", &no_env)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "dc-projects/hello holds a clone of {URL}, not of {other}"
            )),
            "{error}"
        );
    }

    #[tokio::test]
    async fn the_images_user_gets_the_clone_where_the_definition_names_none() {
        let backend = volume_with_definition(true);
        backend.files.lock().unwrap().insert(
            "/target/hello/.devcontainer.json".into(),
            archive(".devcontainer.json", r#"{ "image": "debian" }"#),
        );
        let backend = FakeBackend {
            image_user: "node".into(),
            ..backend
        };
        let planned = plan_url(&backend, URL, None, "1000:1000", &no_env)
            .await
            .unwrap();
        up(&backend, planned).await.unwrap();
        let runs = backend.runs.lock().unwrap().clone();
        assert_eq!(runs[0].0, ["id", "-un"]);
        assert_eq!(runs[1].0[3], "node:");
    }

    #[tokio::test]
    async fn a_workspace_mount_of_its_own_is_not_chowned() {
        let backend = volume_with_definition(true);
        backend.files.lock().unwrap().insert(
            "/target/hello/.devcontainer.json".into(),
            archive(
                ".devcontainer.json",
                r#"{ "image": "debian", "remoteUser": "vscode",
                     "workspaceMount": "source=mine,target=/workspaces,type=volume" }"#,
            ),
        );
        let planned = plan_url(&backend, URL, None, "1000:1000", &no_env)
            .await
            .unwrap();
        up(&backend, planned).await.unwrap();
        // Only the volume of Claude Code's data goes to the remote user
        // (OPS-claude-data-kept-per-workspace §8), never the Definition's own mount.
        let runs = backend.runs.lock().unwrap().clone();
        let given: Vec<&str> = runs.iter().map(|r| r.0.last().unwrap().as_str()).collect();
        assert_eq!(given, ["/brood/claude"]);
    }

    #[tokio::test]
    async fn a_rootless_engine_clones_into_a_host_folder_as_its_root() {
        let root = folder("rootless", "unused", IMAGE)
            .parent()
            .unwrap()
            .join("into");
        let backend = FakeBackend::default();
        let _ = plan_url(&backend, URL, Some(&root), "1000:1000", &no_env).await;
        let helper = backend.created.lock().unwrap()[0].clone();
        assert_eq!(helper.user.as_deref(), Some("0"));
    }

    #[tokio::test]
    async fn the_host_command_runs_in_the_folder_before_the_container_is_created() {
        let source = folder(
            "host-command",
            "alpha",
            r#"{ "image": "debian",
                 "initializeCommand": { "a": "echo made > made-by-host", "b": ["true"] } }"#,
        );
        let backend = FakeBackend::default();
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        up_with(&backend, plan(&source, &no_env).unwrap(), &progress)
            .await
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(source.join("made-by-host")).unwrap(),
            "made\n"
        );
        {
            let phases = phases.lock().unwrap();
            let ran = phases.iter().position(|p| *p == "running-command").unwrap();
            let created = phases.iter().position(|p| *p == "creating").unwrap();
            assert!(ran < created, "{phases:?}");
        }

        let failing = folder(
            "host-fails",
            "alpha",
            r#"{ "image": "debian", "initializeCommand": "exit 3" }"#,
        );
        let backend = FakeBackend::default();
        let error = up(&backend, plan(&failing, &no_env).unwrap())
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("initializeCommand ended with 3"), "{error}");
        assert!(backend.created.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_git_urls_host_command_is_refused_unless_asked_for() {
        let backend = volume_with_definition(true);
        backend.files.lock().unwrap().insert(
            "/target/hello/.devcontainer.json".into(),
            archive(
                ".devcontainer.json",
                r#"{ "image": "debian", "initializeCommand": "touch /tmp/brood-never" }"#,
            ),
        );
        let error = start(
            || Ok(&backend),
            URL,
            None,
            "1000:1000",
            &no_env,
            Request::default(),
            &|_| {},
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("initializeCommand") && error.contains("--allow-host-command"),
            "{error}"
        );
        // With Features, it is refused before the image is pulled or a Feature fetched.
        backend.files.lock().unwrap().insert(
            "/target/hello/.devcontainer.json".into(),
            archive(
                ".devcontainer.json",
                r#"{ "image": "debian", "initializeCommand": "true",
                     "features": { "ghcr.io/devcontainers/features/github-cli:1": {} } }"#,
            ),
        );
        let error = start(
            || Ok(&backend),
            URL,
            None,
            "1000:1000",
            &no_env,
            Request::default(),
            &|_| {},
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(error.contains("initializeCommand"), "{error}");
        assert!(
            !backend
                .calls
                .lock()
                .unwrap()
                .iter()
                .any(|c| c == "pull debian" || c.contains("oras")),
            "{:?}",
            backend.calls.lock().unwrap()
        );
        assert!(
            backend
                .created
                .lock()
                .unwrap()
                .iter()
                .all(|c| c.image == git::HELPER_IMAGE)
        );
    }

    #[tokio::test]
    async fn create_commands_run_until_marked_and_the_start_command_at_each_start() {
        let definition = r#"{ "image": "debian",
            "onCreateCommand": "echo on-create",
            "postCreateCommand": { "a": "echo a", "b": "echo b" },
            "postStartCommand": "echo start" }"#;
        let source = folder("lifecycle", "alpha", definition);
        let backend = FakeBackend::default();
        let up_new = up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        let names =
            |list: &[(String, Command)]| list.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>();
        assert_eq!(
            names(&up_new.create_commands),
            ["onCreateCommand", "postCreateCommand"]
        );
        assert_eq!(names(&up_new.start_commands), ["postStartCommand"]);

        // Stopped, with the create commands marked as done: only the start command.
        backend.containers.lock().unwrap()[0].state = "exited".into();
        let again = up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        assert_eq!(again.outcome, Outcome::Started);
        assert!(again.create_commands.is_empty());
        assert_eq!(names(&again.start_commands), ["postStartCommand"]);

        // Running, its create commands never marked: they run again, then the start command.
        backend
            .run_answers
            .lock()
            .unwrap()
            .push((CREATED_MARKER.into(), 1, String::new()));
        let unmarked = up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        assert_eq!(unmarked.outcome, Outcome::Running);
        assert_eq!(unmarked.create_commands.len(), 2);
        assert_eq!(unmarked.start_commands.len(), 1);

        // Running and marked: nothing.
        backend.run_answers.lock().unwrap().clear();
        let running = up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        assert!(running.create_commands.is_empty() && running.start_commands.is_empty());

        mark_created(&backend, &running.container).await.unwrap();
        let runs = backend.runs.lock().unwrap();
        let (command, user, _) = runs.last().unwrap();
        assert_eq!(user.as_deref(), Some("0"));
        assert!(command.last().unwrap().contains(CREATED_MARKER));
    }

    #[tokio::test]
    async fn start_reports_each_phase_of_a_folder_and_of_a_git_url() {
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        let source = folder("phases", "alpha", IMAGE);
        let backend = FakeBackend::default();
        start(
            || Ok(&backend),
            source.to_str().unwrap(),
            None,
            "1000:1000",
            &no_env,
            Request::default(),
            &progress,
        )
        .await
        .unwrap();
        // The host's logins it gets are missing in the test's home
        // (SEC-logins-host-or-none-chosen §9).
        let expected = [
            "logins-by-remote",
            "claude-data",
            "pulling",
            "creating",
            "starting",
            "logins-missing",
        ];
        assert_eq!(*phases.lock().unwrap(), expected);

        phases.lock().unwrap().clear();
        let backend = volume_with_definition(false);
        start(
            || Ok(&backend),
            URL,
            None,
            "1000:1000",
            &no_env,
            Request::default(),
            &progress,
        )
        .await
        .unwrap();
        assert_eq!(
            *phases.lock().unwrap(),
            [
                "cloning",
                "reading-definition",
                "logins-withheld",
                "claude-data",
                "pulling",
                "creating",
                "starting",
                "giving-clone"
            ]
        );

        let error = start(
            || Ok(&backend),
            "/tmp",
            Some(Path::new("/x")),
            "",
            &no_env,
            Request::default(),
            &progress,
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(error.contains("--into clones a Git URL"), "{error}");
    }

    // Verifies: SEC-host-display-only-where-asked G-28
    // Verifies: SEC-lifecycle-and-host-commands G-11
    // Verifies: SEC-host-ports-allowed-per-start G-27
    #[tokio::test]
    async fn every_source_carries_the_request_whole_into_its_plan() {
        let request = Request {
            allow_host_command: true,
            host_command: Some("\"make\"".into()),
            logins: Some(Logins::HOST),
            git: Some(crate::git_config::Git::None),
            allow_host_ports: true,
            allow_exposure: true,
            allowed: Allowed::default(),
            display: true,
            with_claude: true,
            with_gh: true,
        };
        let filled = Filled {
            default_logins: crate::logins::Defaults::NONE,
            trusted: Vec::new(),
            git_default: crate::git_config::Git::None,
            git_profiles: BTreeMap::new(),
            clones_in: None,
            claude_data: None,
            telemetry: BTreeMap::from([("OTEL_LOGS_EXPORTER".into(), "otlp".into())]),
            collector_port: Some(4318),
            into_is_default: true,
        };
        let settled = Settled {
            request: request.clone(),
            filled: filled.clone(),
        };
        let local = folder("request", "hello", IMAGE);
        let into = local.parent().unwrap().join("into");
        std::fs::create_dir_all(into.join("hello/.git")).unwrap();
        std::fs::write(into.join("hello/.devcontainer.json"), IMAGE).unwrap();
        std::fs::write(
            into.join("hello/.git/config"),
            format!("[remote \"origin\"]\n\turl = {URL}\n"),
        )
        .unwrap();
        let in_volume = volume_with_definition(false);
        let on_host = FakeBackend::default();
        let local_source = local.to_str().unwrap();
        for (source, backend, target) in [
            (local_source, &on_host, None),
            (URL, &in_volume, None),
            (URL, &on_host, Some(into.as_path())),
        ] {
            let (_, planned) = plan_source(
                || Ok(backend),
                source,
                target,
                "1000:1000",
                &no_env,
                settled.clone(),
                &|_| {},
            )
            .await
            .unwrap_or_else(|e| panic!("{source} into {target:?}: {e}"));
            assert_eq!(planned.request, request, "{source} into {target:?}");
            assert_eq!(planned.filled, filled, "{source} into {target:?}");
        }
    }

    // Verifies: API-settings-file-with-program-keys
    #[tokio::test]
    async fn a_default_folder_to_clone_into_leaves_a_url_in_the_volume_where_it_runs_there() {
        let into = folder("default-into", "hello", IMAGE);
        let into = into.parent().unwrap();
        let clone = into.join("hello");
        std::fs::create_dir_all(clone.join(".git")).unwrap();
        std::fs::write(
            clone.join(".git/config"),
            format!("[remote \"origin\"]\n\turl = {URL}\n"),
        )
        .unwrap();
        let request = Settled {
            filled: Filled {
                into_is_default: true,
                ..Filled::default()
            },
            ..Settled::default()
        };
        let source = std::fs::canonicalize(&clone).unwrap().display().to_string();
        for (there, runs_from_host, in_volume) in [
            (false, false, false),
            (true, false, true),
            // A clone left in the volume does not draw a Workspace away from its host folder.
            (true, true, false),
        ] {
            let mut backend = volume_with_definition(there);
            if runs_from_host {
                backend.containers = FakeBackend::with(&[("id", "hello", &source)]).containers;
            }
            let (_, planned) = plan_source(
                || Ok(&backend),
                URL,
                Some(into),
                "1000:1000",
                &no_env,
                request.clone(),
                &|_| {},
            )
            .await
            .unwrap();
            assert_eq!(planned.kind.in_volume(), in_volume);
        }
    }

    // Verifies: API-definition-subset-grown-by-adrs
    // Verifies: SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn start_refuses_a_local_folder_before_it_connects_to_the_engine() {
        let outside = folder(
            "before-engine",
            "alpha",
            r#"{ "image": "debian", "unknown": 1 }"#,
        );
        let unreached =
            || -> Result<&FakeBackend, CoreError> { panic!("the engine was connected") };
        let error = start(
            unreached,
            outside.to_str().unwrap(),
            None,
            "",
            &no_env,
            Request::default(),
            &|_| {},
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(error.contains("unknown"), "{error}");
        let error = start(
            unreached,
            outside.to_str().unwrap(),
            Some(Path::new("/x")),
            "",
            &no_env,
            Request::default(),
            &|_| {},
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(error.contains("--into clones a Git URL"), "{error}");
    }

    #[tokio::test]
    async fn a_host_bind_under_selinux_disables_the_label_and_names_it() {
        // Verifies: SEC-selinux-off-and-no-relabel
        let source = folder("selinux-bind", "alpha", IMAGE);
        let backend = FakeBackend {
            selinux: true,
            ..Default::default()
        };
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        up_with(&backend, plan(&source, &no_env).unwrap(), &progress)
            .await
            .unwrap();
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(created.security_opt, ["label=disable"]);
        assert!(
            phases.lock().unwrap().contains(&"selinux-off"),
            "{phases:?}"
        );
        assert!(Phase::SelinuxOff.detail().unwrap().contains("SELinux"));
    }

    #[tokio::test]
    async fn a_workspace_without_host_binds_keeps_selinux() {
        // Verifies: SEC-selinux-off-and-no-relabel SEC-git-config-in-a-volume
        // git's configuration lies in a volume of the Workspace's own, which is no host bind, with
        // `host` as without git (SEC-git-config-in-a-volume §9). Claude Code's data of a Workspace
        // without that login lies in a volume (OPS-claude-data-kept-per-workspace §8).
        for git in [crate::git_config::Git::Host, crate::git_config::Git::None] {
            let mut backend = volume_with_definition(false);
            backend.selinux = true;
            let phases = std::sync::Mutex::new(Vec::new());
            let progress = |p: Phase| phases.lock().unwrap().push(p.key());
            let request = Request {
                git: Some(git.clone()),
                ..Request::default()
            };
            start(
                || Ok(&backend),
                URL,
                None,
                "1000:1000",
                &no_env,
                request,
                &progress,
            )
            .await
            .unwrap();
            let created = backend.created.lock().unwrap().clone();
            assert!(
                created.iter().all(|c| c.security_opt.is_empty()),
                "{git}: {created:?}"
            );
            let writers = backend.git_writes.lock().unwrap();
            assert!(writers.iter().all(|(c, _)| c.security_opt.is_empty()));
            assert_eq!(writers.is_empty(), git == crate::git_config::Git::None);
            assert!(
                !phases.lock().unwrap().contains(&"selinux-off"),
                "{git}: {phases:?}"
            );
        }
    }

    #[tokio::test]
    async fn without_selinux_a_host_bind_keeps_the_engines_label() {
        // Verifies: SEC-selinux-off-and-no-relabel
        let source = folder("selinux-none", "alpha", IMAGE);
        let backend = FakeBackend::default();
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        up_with(&backend, plan(&source, &no_env).unwrap(), &progress)
            .await
            .unwrap();
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert!(created.security_opt.is_empty());
        assert!(
            !phases.lock().unwrap().contains(&"selinux-off"),
            "{phases:?}"
        );
    }

    #[tokio::test]
    async fn a_clone_into_a_host_folder_under_selinux_disables_the_helpers_label() {
        // Verifies: SEC-selinux-off-and-no-relabel
        let root = folder("selinux-into", "unused", IMAGE)
            .parent()
            .unwrap()
            .join("into");
        let backend = FakeBackend {
            selinux: true,
            ..Default::default()
        };
        // The fake's helper writes nothing, so the clone has no Definition to read.
        let error = plan_url(&backend, URL, Some(&root), "1000:1000", &no_env).await;
        assert!(error.is_err());
        let helper = backend.created.lock().unwrap()[0].clone();
        assert_eq!(helper.mounts[0].kind, crate::MountKind::Bind);
        assert_eq!(helper.security_opt, ["label=disable"]);
    }

    /// The bound a test gives a folder it holds after its first reads, and what a start may take
    /// beyond it.
    const HELD_FOR: std::time::Duration = std::time::Duration::from_millis(20);
    const MARGIN: std::time::Duration = std::time::Duration::from_secs(3);

    /// Runs `run` with `folder` held after each count of answered reads, from one on, until a run
    /// meets no held read and answers. Asserts that each run before fails within the bound, with
    /// the error that names `late` and the bound, and gives how many runs failed.
    async fn held_after_each_read<T: std::fmt::Debug>(
        folder: &Path,
        late: &Path,
        mut run: impl AsyncFnMut() -> Result<T, CoreError>,
    ) -> usize {
        for answered in 1..100 {
            let held = crate::bounded::hold_after(folder, HELD_FOR, answered);
            let began = std::time::Instant::now();
            let ran = run().await;
            let took = began.elapsed();
            drop(held);
            let Err(error) = ran else {
                return answered - 1;
            };
            let error = error.to_string();
            let said = crate::bounded::late(late, HELD_FOR);
            assert!(error.contains(&said), "after {answered} reads: {error}");
            assert!(took < HELD_FOR + MARGIN, "after {answered} reads: {took:?}");
        }
        panic!("the folder was read more than 100 times");
    }

    // Verifies: API-host-folder-reads-bounded
    #[tokio::test]
    async fn a_start_gives_up_its_folder_at_any_read_after_the_first() {
        let source = folder("held-later", "alpha", IMAGE);
        let text = source.display().to_string();
        let failed = held_after_each_read(&source, &source, async || {
            let backend = FakeBackend::default();
            let connect = || Ok(&backend);
            start(
                connect,
                &text,
                None,
                "1:1",
                &no_env,
                Request::default(),
                &|_| {},
            )
            .await
        })
        .await;
        // After its first read the folder is read for its links, for its GitHub remote, for its
        // Definition, for the rules of its mounts, and for the container it has; each is given up.
        assert_eq!(failed, 5);
    }

    // Verifies: API-host-folder-reads-bounded ARC-workspace-paths-and-clone-targets
    #[tokio::test]
    async fn a_clone_into_a_host_folder_gives_it_up_at_the_read_of_its_config_and_after() {
        let (home, env) = env_with_home("held-clone");
        let root = cloned_into("held-clone", IMAGE);
        let clone = root.join("hello");
        let failed = held_after_each_read(&root, &clone, async || {
            let backend = FakeBackend::default();
            let into = Some(root.as_path());
            plan_url_with(
                &backend,
                URL,
                into,
                "1:1",
                &env,
                Request::default(),
                &|_| {},
            )
            .await
        })
        .await;
        // After the folder is made: its `.git/config`, its links, its Definition, the rules of its
        // mounts, and the clones of other repositories they may reach.
        assert_eq!(failed, 5);
        let _ = std::fs::remove_dir_all(&home);
    }
}
