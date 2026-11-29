//! Workspaces: their names (ARC-workspace-paths-and-clone-targets), their start from a Definition
//! through the Backend (API-brood-interprets-devcontainer-json), and their record as container
//! labels with the current one in a file (ARC-workspaces-recorded-as-container-labels).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use brood_devcontainer::{Definition, DefinitionError, Origin};

use crate::claude::{self, Shared};
use crate::features;
use crate::git::{self, Target};
use crate::{Backend, ContainerSpec, CoreError};

/// The label that marks a container as a Workspace and holds its name.
pub const NAME_LABEL: &str = "brood.workspace";
/// The label that holds a Workspace's source.
pub const SOURCE_LABEL: &str = "brood.source";
/// The label that holds the resolved remote user and environment
/// (API-brood-interprets-devcontainer-json §7).
pub const METADATA_LABEL: &str = "devcontainer.metadata";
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
/// of a clone in the volume), its resolved Definition, and the host's logins it shares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub name: String,
    pub source: String,
    pub definition: Definition,
    pub logins: Shared,
    /// The source is a clone in the volume, which `up` gives to the remote user of each new
    /// container (ARC-git-urls-cloned-by-helper §7).
    pub volume_clone: bool,
}

/// Checks, before any call to the engine, that `folder` can start as a Workspace: it is a
/// folder, its name keeps the rules, its Definition holds only what Brood interprets, and it
/// leaves room for the host's logins (SEC-claude-config-shared-by-default). `env` answers
/// `${localEnv:...}` and names the host's folders.
pub fn plan(folder: &Path, env: &dyn Fn(&str) -> Option<String>) -> Result<Plan, CoreError> {
    // One spelling per folder: a trailing slash, `..`, or a symbolic link names the same source.
    let source = std::fs::canonicalize(folder)
        .map_err(|e| refuse(format!("{} is no folder: {e}", folder.display())))?;
    if !source.is_dir() {
        return Err(refuse(format!("{} is no folder", source.display())));
    }
    let name = name_of_folder(&source)?;
    let definition = brood_devcontainer::read(&source, env).map_err(|e| {
        let file = brood_devcontainer::find(&source).unwrap_or_else(|_| source.clone());
        definition_error(&file, e)
    })?;
    check_env_names(&definition)?;
    let logins = claude::share(&definition, env)?;
    Ok(Plan {
        name,
        source: source.display().to_string(),
        definition,
        logins,
        volume_clone: false,
    })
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

/// A step of `brood up` that can take a while, as it begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Cloning a Git URL, or finding the clone made before.
    Cloning(String),
    /// Reading the Definition of a clone in the volume.
    ReadingDefinition,
    /// Pulling the image where the engine lacks it.
    Pulling(String),
    /// Resolving a Feature's digest and fetching it where the volume lacks it.
    FetchingFeature(String),
    /// Installing a Feature into the derived image, by its digest reference.
    InstallingFeature(String),
    /// Creating the container.
    Creating,
    /// Starting the container.
    Starting,
    /// Giving a clone in the volume to the remote user.
    GivingClone,
}

impl Phase {
    /// A stable name of the phase, for the API.
    pub fn key(&self) -> &'static str {
        match self {
            Self::Cloning(_) => "cloning",
            Self::ReadingDefinition => "reading-definition",
            Self::Pulling(_) => "pulling",
            Self::FetchingFeature(_) => "fetching-feature",
            Self::InstallingFeature(_) => "installing-feature",
            Self::Creating => "creating",
            Self::Starting => "starting",
            Self::GivingClone => "giving-clone",
        }
    }

    /// What the phase works on, where it names one: the URL, the image, or the Feature.
    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Cloning(what)
            | Self::Pulling(what)
            | Self::FetchingFeature(what)
            | Self::InstallingFeature(what) => Some(what),
            _ => None,
        }
    }
}

/// Where `brood up` reports each phase as it begins; it may be called from any thread.
pub type Progress<'a> = &'a (dyn Fn(Phase) + Send + Sync);

/// Starts `source`, a local folder or a Git URL, as a Workspace, as `brood up` does: plans it,
/// cloning a URL into the volume or into `into`, and brings it up, reporting each phase to
/// `progress`.
pub async fn start<B: Backend>(
    backend: &B,
    source: &str,
    into: Option<&Path>,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    progress: Progress<'_>,
) -> Result<Up, CoreError> {
    let plan = if git::is_url(source) {
        plan_url_with(backend, source, into, host_user, env, progress).await?
    } else if into.is_some() {
        return Err(refuse(format!(
            "--into clones a Git URL, and {source} is none"
        )));
    } else {
        plan(Path::new(source), env)?
    };
    up_with(backend, plan, progress).await
}

/// Clones the Git URL `url` into the volume `dc-projects`, or into the host folder `into`, or
/// finds the clone made before, and checks it as `plan` checks a folder (G-4,
/// ARC-git-urls-cloned-by-helper). A clone on the host starts as a local folder. `host_user`
/// (`uid:gid`) owns a clone on the host.
pub async fn plan_url<B: Backend>(
    backend: &B,
    url: &str,
    into: Option<&Path>,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<Plan, CoreError> {
    plan_url_with(backend, url, into, host_user, env, &|_| {}).await
}

/// `plan_url`, reporting each phase to `progress`.
pub async fn plan_url_with<B: Backend>(
    backend: &B,
    url: &str,
    into: Option<&Path>,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    progress: Progress<'_>,
) -> Result<Plan, CoreError> {
    let name = git::repo_name(url)?;
    if let Some(dir) = into {
        progress(Phase::Cloning(url.to_string()));
        let cloned = git::clone(backend, url, &Target::Host(dir.to_path_buf()), host_user).await?;
        let folder = cloned.folder.expect("a clone on the host has a folder");
        return plan(&folder, env);
    }
    // A name another source holds is refused before anything is cloned or reused.
    if let Some(other) = list(backend).await?.into_iter().find(|w| w.name == name)
        && other.source != url
    {
        return Err(taken(&name, &other));
    }
    progress(Phase::Cloning(url.to_string()));
    git::clone(backend, url, &Target::Volume, host_user).await?;
    progress(Phase::ReadingDefinition);
    let (file, text) = git::read_definition(backend, &name).await?;
    let origin = Origin::Volume {
        volume: git::VOLUME,
        name: &name,
    };
    let mut definition = brood_devcontainer::resolve_from(origin, &file, &text, env)
        .map_err(|e| definition_error(&file, e))?;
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
    check_env_names(&definition)?;
    let logins = claude::share(&definition, env)?;
    Ok(Plan {
        name,
        source: url.to_string(),
        definition,
        logins,
        volume_clone: true,
    })
}

/// The refusal of a name the Workspace `other`, from another source, holds.
fn taken(name: &str, other: &Workspace) -> CoreError {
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
fn check_env_names(d: &Definition) -> Result<(), CoreError> {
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

/// The container a planned Workspace is created from: its Definition's image, mounts, user, and
/// environment, with the labels that record it.
pub fn spec(plan: &Plan) -> ContainerSpec {
    let d = &plan.definition;
    let mut metadata = serde_json::Map::new();
    if let Some(user) = d.remote_user.as_ref().or(d.container_user.as_ref()) {
        metadata.insert("remoteUser".into(), user.clone().into());
    }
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
    let labels = HashMap::from([
        (NAME_LABEL.to_string(), plan.name.clone()),
        (SOURCE_LABEL.to_string(), plan.source.clone()),
        (
            METADATA_LABEL.to_string(),
            serde_json::Value::Array(vec![metadata.into()]).to_string(),
        ),
    ]);
    let mut mounts = vec![d.workspace_mount.clone()];
    mounts.extend(d.mounts.iter().cloned());
    mounts.extend(plan.logins.mounts.iter().cloned());
    ContainerSpec {
        image: d.image.clone(),
        labels,
        env: d
            .container_env
            .iter()
            .chain(plan.logins.env.iter().map(|(k, v)| (k, v)))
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
    }
}

/// What `brood up` did to reach a running Workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It created and started a new container.
    Created,
    /// It started the stopped container of the Workspace.
    Started,
    /// The Workspace was running already.
    Running,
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
    let existing = list(backend)
        .await?
        .into_iter()
        .find(|w| w.name == plan.name);
    let (container, outcome) = match existing {
        Some(other) if other.source != plan.source => return Err(taken(&plan.name, &other)),
        Some(same) if same.state == "running" => (same.container, Outcome::Running),
        Some(same) if matches!(same.state.as_str(), "created" | "exited") => {
            // The engine starts no bind of a missing source.
            claude::create_missing(&plan.logins.folders)?;
            progress(Phase::Starting);
            backend.start(&same.container).await?;
            (same.container, Outcome::Started)
        }
        Some(same) => {
            return Err(refuse(format!(
                "the Workspace '{}' is {}, and brood starts only a created or exited one; try \
                 again, or remove its container {}",
                plan.name,
                same.state,
                short(&same.container)
            )));
        }
        None => {
            progress(Phase::Pulling(plan.definition.image.clone()));
            backend.pull(&plan.definition.image).await?;
            // The image with the Definition's Features installed, built where the engine lacks
            // it (ARC-features-fetched-and-committed).
            let image = features::derive(backend, &plan.definition, progress).await?;
            claude::create_missing(&plan.logins.folders)?;
            progress(Phase::Creating);
            let mut container_spec = spec(&plan);
            container_spec.image = image;
            let container = backend.create(container_spec).await?;
            progress(Phase::Starting);
            backend.start(&container).await?;
            if plan.volume_clone {
                progress(Phase::GivingClone);
                give_clone(backend, &container, &plan.name, &plan.definition).await?;
            }
            (container, Outcome::Created)
        }
    };
    let d = plan.definition;
    Ok(Up {
        name: plan.name,
        source: plan.source,
        container,
        folder: d.workspace_folder,
        user: d.remote_user.or(d.container_user),
        outcome,
    })
}

/// Gives a clone in the volume, cloned as root, to the remote user of a new container: the
/// Definition's, otherwise the image's. Only the clone's own mount is touched
/// (ARC-git-urls-cloned-by-helper §6, §7).
async fn give_clone<B: Backend>(
    backend: &B,
    container: &str,
    name: &str,
    d: &Definition,
) -> Result<(), CoreError> {
    if d.workspace_mount.subpath.as_deref() != Some(name) {
        return Ok(());
    }
    let user = match d.remote_user.as_ref().or(d.container_user.as_ref()) {
        Some(user) => user.clone(),
        None => {
            let (code, output) = backend
                .run(container, ["id", "-un"].map(String::from).to_vec(), None)
                .await?;
            if code != 0 {
                return Ok(());
            }
            output.trim().to_string()
        }
    };
    if user.is_empty() || user == "root" || user == "0" {
        return Ok(());
    }
    let folder = d.workspace_mount.target.clone();
    // `-h` changes a link itself, never what it points to; `user:` gives its login group too.
    let owner = format!("{user}:");
    let command = ["chown", "-R", "-h", &owner, &folder]
        .map(String::from)
        .to_vec();
    let (code, output) = backend.run(container, command, Some("0".into())).await?;
    if code != 0 {
        return Err(refuse(format!(
            "brood could not give the clone at {folder} to {user}: {}",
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
}

/// The Workspaces on the engine, by name (ARC-workspaces-recorded-as-container-labels §2).
pub async fn list<B: Backend>(backend: &B) -> Result<Vec<Workspace>, CoreError> {
    let mut workspaces: Vec<Workspace> = backend
        .list(NAME_LABEL)
        .await?
        .into_iter()
        .filter_map(|c| {
            Some(Workspace {
                name: c.labels.get(NAME_LABEL)?.clone(),
                source: c.labels.get(SOURCE_LABEL).cloned().unwrap_or_default(),
                state: c.state,
                container: c.id,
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
/// `~/.local/state/brood/current` (ARC-workspaces-recorded-as-container-labels §4).
pub fn current_file() -> Result<PathBuf, CoreError> {
    current_file_in(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"))
}

/// The file that names the current Workspace, for the given `XDG_STATE_HOME` and `HOME`.
fn current_file_in(
    state_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Result<PathBuf, CoreError> {
    let base = match state_home.filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => {
            let home =
                home.ok_or_else(|| refuse("neither XDG_STATE_HOME nor HOME is set".into()))?;
            PathBuf::from(home).join(".local").join("state")
        }
    };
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

/// The container a command acts on: the one given, or the current Workspace's (§5).
pub async fn resolve<B: Backend>(
    backend: &B,
    given: Option<&str>,
    file: &Path,
) -> Result<String, CoreError> {
    if let Some(container) = given {
        return Ok(container.to_string());
    }
    let name = match std::fs::read_to_string(file) {
        Ok(text) => text.trim().to_string(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(CoreError::Io(e)),
    };
    if name.is_empty() {
        return Err(refuse(
            "no container given and no current Workspace; choose one with `brood use <name>`"
                .into(),
        ));
    }
    match find(backend, &name).await {
        Ok(workspace) if workspace.state != "running" => Err(refuse(format!(
            "the current Workspace '{name}' is {}; start it with `brood up {}`",
            workspace.state, workspace.source
        ))),
        Ok(workspace) => Ok(workspace.container),
        Err(_) => Err(refuse(format!(
            "the current Workspace '{name}' has no container any more; choose another with \
             `brood use <name>`"
        ))),
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-workspace-paths-and-clone-targets API-brood-interprets-devcontainer-json G-13
    //! Verifies: ARC-workspaces-recorded-as-container-labels ARC-backends-start-containers
    //! Verifies: SEC-claude-config-shared-by-default ARC-git-urls-cloned-by-helper G-4
    //! Verifies: API-devcontainer-json-subset-with-features ARC-features-fetched-and-committed
    use super::*;
    use crate::fake::FakeBackend;
    use crate::{ContainerSummary, MountKind};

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

    /// No variable but a `HOME` of the tests' own, where the logins' folders are made.
    fn no_env(name: &str) -> Option<String> {
        (name == "HOME").then(|| {
            std::env::temp_dir()
                .join(format!("brood-ws-home-{}", std::process::id()))
                .display()
                .to_string()
        })
    }

    /// A fresh, canonical folder `<tmp>/<case>/<name>` holding `definition` as its
    /// `.devcontainer/devcontainer.json`.
    fn folder(case: &str, name: &str, definition: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("brood-ws-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join(name);
        std::fs::create_dir_all(dir.join(".devcontainer")).unwrap();
        std::fs::write(dir.join(".devcontainer/devcontainer.json"), definition).unwrap();
        std::fs::canonicalize(dir).unwrap()
    }

    const IMAGE: &str = r#"{ "image": "debian:bookworm-slim" }"#;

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
        let spec = spec(&plan(&source, &no_env).unwrap());
        assert_eq!(spec.image, "debian:bookworm-slim");
        assert_eq!(spec.user.as_deref(), Some("root"));
        // The logins every Workspace shares follow the Definition's own.
        assert_eq!(
            spec.env,
            [
                "A=1",
                "CLAUDE_CONFIG_DIR=/brood/claude",
                "GH_CONFIG_DIR=/brood/gh"
            ]
        );
        assert_eq!(spec.working_dir, "/workspaces/alpha");
        assert_eq!(spec.mounts.len(), 4);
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
                "pulling",
                "fetching-feature",
                "installing-feature",
                "creating",
                "starting"
            ]
        );
    }

    #[tokio::test]
    async fn up_pulls_creates_and_starts_a_new_workspace() {
        let source = folder("up", "alpha", IMAGE);
        let backend = FakeBackend::default();
        let up = up(&backend, plan(&source, &no_env).unwrap()).await.unwrap();
        assert_eq!(up.name, "alpha");
        assert_eq!(up.folder, "/workspaces/alpha");
        assert_eq!(up.outcome, Outcome::Created);
        assert_eq!(
            *backend.calls.lock().unwrap(),
            ["pull debian:bookworm-slim", "create", "start new0"]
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
        assert!(use_workspace(&backend, "gamma", &file).await.is_err());

        let gone = FakeBackend::with(&[("1", "alpha", "/src/alpha")]);
        let error = resolve(&gone, None, &file).await.unwrap_err().to_string();
        assert!(
            error.contains("'beta' has no container any more"),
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

    #[tokio::test]
    async fn up_shares_the_hosts_logins_and_makes_their_missing_folders() {
        let source = folder("logins", "alpha", IMAGE);
        let home = source.parent().unwrap().join("home");
        let home_str = home.display().to_string();
        let env = move |name: &str| (name == "HOME").then(|| home_str.clone());
        let backend = FakeBackend::default();
        let planned = plan(&source, &env).unwrap();
        // Nothing is made before the engine is reached.
        assert!(!home.exists());
        up(&backend, planned).await.unwrap();
        assert!(home.join(".claude").is_dir() && home.join(".config/gh").is_dir());
        let created = backend.created.lock().unwrap()[0].clone();
        let targets: Vec<&str> = created.mounts.iter().map(|m| m.target.as_str()).collect();
        assert_eq!(targets, ["/workspaces/alpha", "/brood/claude", "/brood/gh"]);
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
        assert!(planned.volume_clone);
        let helper = backend.created.lock().unwrap()[1].clone();
        assert_eq!(helper.image, git::HELPER_IMAGE);
        assert_eq!(helper.entrypoint, ["git", "clone", "--", URL, "hello"]);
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
        // The fresh clone goes to the remote user, as root.
        let runs = backend.runs.lock().unwrap().clone();
        assert_eq!(runs.len(), 1);
        assert_eq!(
            runs[0].0,
            ["chown", "-R", "-h", "vscode:", "/workspaces/hello"]
        );
        assert_eq!(runs[0].1.as_deref(), Some("0"));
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
        // A new container gets the clone for its user, whoever cloned it.
        up(&backend, planned).await.unwrap();
        assert_eq!(backend.runs.lock().unwrap().len(), 1);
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

    #[tokio::test]
    async fn a_clone_into_a_host_folder_runs_as_the_host_user_and_starts_as_a_folder() {
        let root = folder("into", "unused", IMAGE)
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
        let backend = FakeBackend::default();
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
                     "workspaceMount": "source=dc-projects,target=/workspaces,type=volume" }"#,
            ),
        );
        let planned = plan_url(&backend, URL, None, "1000:1000", &no_env)
            .await
            .unwrap();
        up(&backend, planned).await.unwrap();
        assert!(backend.runs.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_rootless_engine_clones_into_a_host_folder_as_its_root() {
        let root = folder("rootless", "unused", IMAGE)
            .parent()
            .unwrap()
            .join("into");
        let backend = FakeBackend {
            rootless: true,
            ..Default::default()
        };
        let _ = plan_url(&backend, URL, Some(&root), "1000:1000", &no_env).await;
        let helper = backend.created.lock().unwrap()[0].clone();
        assert_eq!(helper.user.as_deref(), Some("0"));
    }

    #[tokio::test]
    async fn start_reports_each_phase_of_a_folder_and_of_a_git_url() {
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        let source = folder("phases", "alpha", IMAGE);
        let backend = FakeBackend::default();
        start(
            &backend,
            source.to_str().unwrap(),
            None,
            "1000:1000",
            &no_env,
            &progress,
        )
        .await
        .unwrap();
        assert_eq!(*phases.lock().unwrap(), ["pulling", "creating", "starting"]);

        phases.lock().unwrap().clear();
        let backend = volume_with_definition(false);
        start(&backend, URL, None, "1000:1000", &no_env, &progress)
            .await
            .unwrap();
        assert_eq!(
            *phases.lock().unwrap(),
            [
                "cloning",
                "reading-definition",
                "pulling",
                "creating",
                "starting",
                "giving-clone"
            ]
        );

        let error = start(
            &backend,
            "/tmp",
            Some(Path::new("/x")),
            "",
            &no_env,
            &progress,
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(error.contains("--into clones a Git URL"), "{error}");
    }
}
