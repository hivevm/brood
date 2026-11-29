//! Workspaces: their names (ARC-workspace-paths-per-checkout), their start from a Definition
//! through the Backend (API-brood-interprets-devcontainer-json), and their record as container
//! labels with the current one in a file (ARC-workspaces-recorded-as-container-labels).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use brood_devcontainer::{Definition, DefinitionError};

use crate::claude::{self, Arranged, Sharing};
use crate::{Backend, ContainerSpec, CoreError};

/// The label that marks a container as a Workspace and holds its name.
pub const NAME_LABEL: &str = "brood.workspace";
/// The label that holds a Workspace's source.
pub const SOURCE_LABEL: &str = "brood.source";
/// The label that holds the resolved remote user and environment
/// (API-brood-interprets-devcontainer-json §7).
pub const METADATA_LABEL: &str = "devcontainer.metadata";
/// The longest name a Workspace may have (ARC-workspace-paths-per-checkout §6).
const MAX_NAME: usize = 63;

/// What the container runs, so that it keeps running without a command of the image's: it waits
/// for `SIGTERM` and ends at once on it, as the reference implementation's default does.
const KEEP_RUNNING: &str = "echo Container started\n\
                            trap \"exit 0\" 15\n\
                            while sleep 1 & wait $!; do :; done";

fn refuse(message: String) -> CoreError {
    CoreError::Workspace(message)
}

/// Checks a Workspace name against ARC-workspace-paths-per-checkout §6 and returns it.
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

/// A local folder checked to start as a Workspace: its name, its absolute path, its resolved
/// Definition, and its agent configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub name: String,
    pub source: PathBuf,
    pub definition: Definition,
    pub agent: Arranged,
}

/// Checks, before any call to the engine, that `folder` can start as a Workspace: it is a
/// folder, its name keeps the rules, its Definition holds only what Brood interprets, and its
/// mounts let `isolate_claude` keep the host's Claude configuration out where it asks for that.
/// `env` answers `${localEnv:...}` and names the host's folders.
pub fn plan(
    folder: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    isolate_claude: bool,
) -> Result<Plan, CoreError> {
    // One spelling per folder: a trailing slash, `..`, or a symbolic link names the same source.
    let source = std::fs::canonicalize(folder)
        .map_err(|e| refuse(format!("{} is no folder: {e}", folder.display())))?;
    if !source.is_dir() {
        return Err(refuse(format!("{} is no folder", source.display())));
    }
    let name = name_of_folder(&source)?;
    let definition = brood_devcontainer::read(&source, env).map_err(|e| match e {
        // These two name a property but not the file it lies in.
        DefinitionError::Invalid { .. } | DefinitionError::UnknownVariable(_) => {
            let file = brood_devcontainer::find(&source).unwrap_or_else(|_| source.clone());
            refuse(format!("{}: {e}", file.display()))
        }
        e => refuse(e.to_string()),
    })?;
    check_env_names(&definition)?;
    let agent = claude::arrange(&definition, &name, isolate_claude, env)?;
    Ok(Plan {
        name,
        source,
        definition,
        agent,
    })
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
        (SOURCE_LABEL.to_string(), plan.source.display().to_string()),
        (
            METADATA_LABEL.to_string(),
            serde_json::Value::Array(vec![metadata.into()]).to_string(),
        ),
        (
            claude::LABEL.to_string(),
            plan.agent.sharing.as_str().to_string(),
        ),
    ]);
    ContainerSpec {
        image: d.image.clone(),
        labels,
        env: d
            .container_env
            .iter()
            .chain(plan.agent.env.iter().map(|(k, v)| (k, v)))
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
        mounts: plan.agent.mounts.clone(),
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
    pub source: PathBuf,
    pub container: String,
    /// The folder in the container that tools open.
    pub folder: String,
    /// The user the Brood Server runs as; the image's where `None`.
    pub user: Option<String>,
    pub outcome: Outcome,
    /// How it holds its agent configuration.
    pub claude: String,
}

/// Brings a planned Workspace up. It refuses a name another source already holds; a Workspace
/// brought up again from its own source is the same one, started where it stopped.
pub async fn up<B: Backend>(backend: &B, plan: Plan) -> Result<Up, CoreError> {
    let wanted = plan.source.display().to_string();
    let existing = list(backend)
        .await?
        .into_iter()
        .find(|w| w.name == plan.name);
    let found_claude = existing.as_ref().map(|w| w.claude.clone());
    let (container, outcome) = match existing {
        Some(other) if other.source != wanted => {
            return Err(refuse(format!(
                "a Workspace named '{}' already exists, from {}; rename the folder, or remove \
                 that Workspace's container {}",
                plan.name,
                if other.source.is_empty() {
                    "an unknown source"
                } else {
                    &other.source
                },
                short(&other.container)
            )));
        }
        Some(same) if (same.claude == Sharing::Isolated.as_str()) != plan.agent.is_isolated() => {
            return Err(refuse(format!(
                "the Workspace '{}' was started {} --isolate-claude, and its mounts cannot change; \
                 run `brood up` {} it, or remove its container {} first",
                plan.name,
                if plan.agent.is_isolated() {
                    "without"
                } else {
                    "with"
                },
                if plan.agent.is_isolated() {
                    "without"
                } else {
                    "with"
                },
                short(&same.container)
            )));
        }
        Some(same) if same.state == "running" => (same.container, Outcome::Running),
        Some(same) if matches!(same.state.as_str(), "created" | "exited") => {
            // The user may have removed the isolated folder; the engine starts no bind of a
            // missing source.
            if let Some(folder) = &plan.agent.folder {
                claude::create_folder(folder)?;
            }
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
            backend.pull(&plan.definition.image).await?;
            if let Some(folder) = &plan.agent.folder {
                claude::create_folder(folder)?;
            }
            let container = backend.create(spec(&plan)).await?;
            backend.start(&container).await?;
            (container, Outcome::Created)
        }
    };
    let d = plan.definition;
    let claude = match found_claude {
        Some(label) if label.is_empty() => "-".to_string(),
        Some(label) => label,
        None => plan.agent.sharing.as_str().to_string(),
    };
    Ok(Up {
        claude,
        name: plan.name,
        source: plan.source,
        container,
        folder: d.workspace_folder,
        user: d.remote_user.or(d.container_user),
        outcome,
    })
}

/// A Workspace as `brood ls` shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub name: String,
    pub source: String,
    pub state: String,
    pub container: String,
    /// The `brood.claude` label: `shared`, `isolated`, `none`, or empty on a container that
    /// has none.
    pub claude: String,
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
                claude: c.labels.get(claude::LABEL).cloned().unwrap_or_default(),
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
    //! Verifies: ARC-workspace-paths-per-checkout API-brood-interprets-devcontainer-json G-13
    //! Verifies: ARC-workspaces-recorded-as-container-labels ARC-backends-start-containers
    //! Verifies: SEC-claude-config-shared-by-default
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

    fn no_env(_: &str) -> Option<String> {
        None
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
        let plain = plan(&source, &no_env, false).unwrap();
        let slash = plan(Path::new(&format!("{}/", source.display())), &no_env, false).unwrap();
        let dotdot = plan(&source.join("..").join("alpha"), &no_env, false).unwrap();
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
        let spec = spec(&plan(&source, &no_env, false).unwrap());
        assert_eq!(spec.image, "debian:bookworm-slim");
        assert_eq!(spec.user.as_deref(), Some("root"));
        assert_eq!(spec.env, ["A=1"]);
        assert_eq!(spec.working_dir, "/workspaces/alpha");
        assert_eq!(spec.mounts.len(), 2);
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
        let spec = spec(&plan(&source, &no_env, false).unwrap());
        assert_eq!(spec.labels[METADATA_LABEL], r#"[{"remoteUser":"node"}]"#);
    }

    #[test]
    fn a_definition_with_features_is_refused_by_name_before_the_engine() {
        let source = folder(
            "features",
            "alpha",
            r#"{ "image": "debian", "features": { "ghcr.io/devcontainers/features/node:1": {} } }"#,
        );
        let error = plan(&source, &no_env, false).unwrap_err().to_string();
        assert!(error.contains("features"), "{error}");
        let bad = folder(
            "badvalue",
            "alpha",
            r#"{ "image": "debian", "containerEnv": [] }"#,
        );
        let error = plan(&bad, &no_env, false).unwrap_err().to_string();
        assert!(
            error.starts_with(&format!(
                "{}: containerEnv:",
                bad.join(".devcontainer/devcontainer.json").display()
            )),
            "{error}"
        );
    }

    #[tokio::test]
    async fn up_pulls_creates_and_starts_a_new_workspace() {
        let source = folder("up", "alpha", IMAGE);
        let backend = FakeBackend::default();
        let up = up(&backend, plan(&source, &no_env, false).unwrap())
            .await
            .unwrap();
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
        up(&backend, plan(&source, &no_env, false).unwrap())
            .await
            .unwrap();
        let again = up(&backend, plan(&source, &no_env, false).unwrap())
            .await
            .unwrap();
        assert_eq!(again.outcome, Outcome::Running);
        assert_eq!(again.container, "new0");
        assert_eq!(backend.created.lock().unwrap().len(), 1);

        backend.containers.lock().unwrap()[0].state = "exited".into();
        let restarted = up(&backend, plan(&source, &no_env, false).unwrap())
            .await
            .unwrap();
        assert_eq!(restarted.outcome, Outcome::Started);
        assert_eq!(backend.calls.lock().unwrap().last().unwrap(), "start new0");
        assert_eq!(backend.created.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_name_another_source_holds_is_refused_naming_it() {
        let source = folder("taken", "alpha", IMAGE);
        let backend = FakeBackend::with(&[("abcdef0123456789", "alpha", "/elsewhere/alpha")]);
        let error = up(&backend, plan(&source, &no_env, false).unwrap())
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
            let error = plan(&source, &no_env, false).unwrap_err().to_string();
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
        let error = up(&backend, plan(&source, &no_env, false).unwrap())
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("'alpha' is paused"), "{error}");
        assert!(backend.calls.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn isolation_makes_the_own_folder_labels_it_and_cannot_be_switched_later() {
        let source = folder(
            "isolate",
            "alpha",
            r#"{ "image": "debian", "containerEnv": { "CLAUDE_CONFIG_DIR": "/cfg" } }"#,
        );
        let state = source.parent().unwrap().join("state");
        let state_str = state.display().to_string();
        let env = move |name: &str| match name {
            "XDG_STATE_HOME" => Some(state_str.clone()),
            "HOME" => Some("/nonexistent/home".to_string()),
            _ => None,
        };
        let backend = FakeBackend::default();
        let up = up(&backend, plan(&source, &env, true).unwrap())
            .await
            .unwrap();
        assert_eq!(up.claude, "isolated");
        let own = state.join("brood/claude/alpha");
        assert!(own.is_dir(), "{} was not made", own.display());
        let created = backend.created.lock().unwrap()[0].clone();
        assert_eq!(created.labels[claude::LABEL], "isolated");
        let mount = created.mounts.last().unwrap();
        assert_eq!(mount.target, "/cfg");
        assert_eq!(mount.source.as_deref(), Some(own.to_str().unwrap()));
        assert_eq!(list(&backend).await.unwrap()[0].claude, "isolated");

        // The same Workspace without isolation is refused, naming the way out.
        let error = super::up(&backend, plan(&source, &env, false).unwrap())
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("was started with --isolate-claude, and its mounts cannot change"),
            "{error}"
        );
        assert_eq!(backend.created.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_workspace_without_the_label_counts_as_not_isolated() {
        let source = folder("nolabel", "alpha", IMAGE);
        let backend =
            FakeBackend::with(&[("abcdef", "alpha", source.display().to_string().as_str())]);
        let again = up(&backend, plan(&source, &no_env, false).unwrap())
            .await
            .unwrap();
        assert_eq!(again.outcome, Outcome::Running);
        let home = |name: &str| (name == "HOME").then(|| "/nonexistent/home".to_string());
        let error = up(&backend, plan(&source, &home, true).unwrap())
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("was started without --isolate-claude"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn a_stopped_isolated_workspace_gets_its_folder_back_before_it_starts() {
        let source = folder("refolder", "alpha", IMAGE);
        let state = source.parent().unwrap().join("state");
        let state_str = state.display().to_string();
        let env = move |name: &str| (name == "XDG_STATE_HOME").then(|| state_str.clone());
        let backend = FakeBackend::default();
        up(&backend, plan(&source, &env, true).unwrap())
            .await
            .unwrap();
        let own = state.join("brood/claude/alpha");
        std::fs::remove_dir_all(&own).unwrap();
        backend.containers.lock().unwrap()[0].state = "exited".into();
        let again = up(&backend, plan(&source, &env, true).unwrap())
            .await
            .unwrap();
        assert_eq!(again.outcome, Outcome::Started);
        assert!(own.is_dir());
    }
}
