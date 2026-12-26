//! `brood up`, `brood ls`, and `brood use` against a real engine. Run by
//! scripts/check-integration.sh, which builds the server binaries and sets BROOD_SERVER_DIR. The
//! tests of refusals need no engine, since Brood refuses before it calls one.
//! Verifies: G-3 G-5 G-9 G-11 API-definition-subset-grown-by-adrs
//! Verifies: ARC-workspace-paths-and-clone-targets ARC-workspaces-recorded-as-container-labels ARC-record-labels-in-one-module
//! Verifies: API-definition-subset-grown-by-adrs ARC-features-fetched-and-committed
//! Verifies: SEC-lifecycle-and-host-commands G-22 API-daemon-exposes-app-ports
//! Verifies: ARC-host-ids-gated-per-engine Q-4
//! Verifies: ARC-images-built-from-dockerfile G-21 API-run-args-named-or-refused

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use bollard::Docker;
use bollard::query_parameters::{ListContainersOptionsBuilder, RemoveContainerOptionsBuilder};

/// A folder of its own for one test, removed at the end with every Workspace started from it.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(case: &str) -> Self {
        let root = std::env::temp_dir().join(format!("brood-it-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("state")).unwrap();
        Self { root }
    }

    /// A folder `<root>/<parent>/<name>` whose Dev Container runs `image`.
    fn definition(&self, parent: &str, name: &str, image: &str) -> PathBuf {
        self.definition_of(parent, name, &format!("{{ \"image\": \"{image}\" }}\n"))
    }

    /// A folder `<root>/<parent>/<name>` with `text` as its `devcontainer.json`.
    fn definition_of(&self, parent: &str, name: &str, text: &str) -> PathBuf {
        let folder = self.root.join(parent).join(name);
        std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
        std::fs::write(folder.join(".devcontainer").join("devcontainer.json"), text).unwrap();
        folder
    }

    /// `brood` with this test's state directory, and a home of its own, so that the logins
    /// every Workspace shares are never the user's.
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_brood"));
        command
            .env("XDG_STATE_HOME", self.root.join("state"))
            .env("HOME", self.root.join("home"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("GH_CONFIG_DIR")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_DATA_HOME");
        command
    }

    /// Runs `brood <args>` with this test's state directory and home.
    fn brood(&self, args: &[&str]) -> (bool, String, String) {
        let mut command = self.command();
        command.args(args);
        let Output {
            status,
            stdout,
            stderr,
        } = command.output().expect("run brood");
        (
            status.success(),
            String::from_utf8_lossy(&stdout).into_owned(),
            String::from_utf8_lossy(&stderr).into_owned(),
        )
    }

    fn up(&self, folder: &Path) -> (bool, String, String) {
        // Its image has curl and bash, and the test downloads no Claude Code.
        self.brood(&["up", "--no-claude", folder.to_str().unwrap()])
    }

    /// Runs `brood shell` on the current Workspace with `input` piped in, and returns what it
    /// printed.
    fn shell(&self, input: &str) -> String {
        let mut child = self
            .command()
            .arg("shell")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run brood shell");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().expect("brood shell ends");
        format!(
            "{}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let root = self.root.display().to_string();
        let _ = std::thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            runtime.block_on(async {
                let Ok(docker) = Docker::connect_with_defaults() else {
                    return;
                };
                let filters = std::collections::HashMap::from([("label", vec!["brood.workspace"])]);
                let options = ListContainersOptionsBuilder::new()
                    .all(true)
                    .filters(&filters)
                    .build();
                for container in docker
                    .list_containers(Some(options))
                    .await
                    .unwrap_or_default()
                {
                    let source = container
                        .labels
                        .as_ref()
                        .and_then(|l| l.get("brood.source"))
                        .cloned()
                        .unwrap_or_default();
                    if let (true, Some(id)) = (source.starts_with(&root), container.id) {
                        let options = RemoveContainerOptionsBuilder::new().force(true).build();
                        let _ = docker.remove_container(&id, Some(options)).await;
                    }
                }
            });
            let _ = std::fs::remove_dir_all(&root);
        })
        .join();
    }
}

#[test]
fn up_refuses_a_local_feature_naming_it() {
    let scratch = Scratch::new("features");
    let folder = scratch.definition_of(
        "a",
        "alpha",
        r#"{ "image": "debian", "features": { "./local-feature": {} } }"#,
    );
    // No engine is reached: DOCKER_HOST points nowhere, and the refusal comes first.
    let output = Command::new(env!("CARGO_BIN_EXE_brood"))
        .args(["up", folder.to_str().unwrap()])
        .env("DOCKER_HOST", "unix:///nonexistent/brood.sock")
        .output()
        .expect("run brood");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "brood up accepted a local Feature"
    );
    assert!(stderr.contains("./local-feature"), "{stderr}");
    assert!(!stderr.contains("container engine"), "{stderr}");
}

#[test]
fn up_refuses_a_folder_name_outside_the_rule() {
    let scratch = Scratch::new("badname");
    let folder = scratch.definition("a", "my app", "debian:bookworm-slim");
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(!ok, "brood up accepted 'my app'");
    assert!(stderr.contains("'my app' is no Workspace name"), "{stderr}");
}

#[test]
#[ignore = "needs a container engine"]
fn two_workspaces_are_started_listed_chosen_and_kept_apart() {
    let scratch = Scratch::new("up");
    let pid = std::process::id();
    let alpha_name = format!("brood-it-alpha-{pid}");
    let beta_name = format!("brood-it-beta-{pid}");
    let alpha = scratch.definition_of(
        "a",
        &alpha_name,
        r#"{
            // The image of the template, its user named as VS Code reads it from the image.
            "image": "mcr.microsoft.com/devcontainers/base:debian",
            "remoteUser": "vscode",
            "containerEnv": { "BROOD_A": "a", "BROOD_C": "c" },
            "remoteEnv": {
                "BROOD_B": "${containerWorkspaceFolder}",
                "BROOD_C": null,
                "BROOD_D": "${containerEnv:BROOD_A}-${containerEnv:BROOD_NONE:dflt}",
            },
        }"#,
    );
    std::fs::write(alpha.join("marker"), "here\n").unwrap();
    let beta = scratch.definition("a", &beta_name, "debian:bookworm-slim");

    // brood up: a Workspace named after the folder, at /workspaces/<name>, reached by its server.
    let (ok, stdout, stderr) = scratch.up(&alpha);
    assert!(ok, "brood up alpha failed: {stderr}");
    assert!(
        stdout.contains(&format!("workspace: {alpha_name}")),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("folder:    /workspaces/{alpha_name}")),
        "{stdout}"
    );
    assert!(stdout.contains("user:      vscode"), "{stdout}");
    assert!(stdout.contains("server:    brood-server"), "{stdout}");
    let (ok, stdout, stderr) = scratch.up(&beta);
    assert!(ok, "brood up beta failed: {stderr}");
    assert!(stdout.contains("user:      root"), "{stdout}");

    // The same source again, spelled with a trailing slash, is the same Workspace.
    let (ok, stdout, stderr) =
        scratch.brood(&["up", "--no-claude", &format!("{}/", alpha.display())]);
    assert!(ok, "brood up alpha/ again failed: {stderr}");
    assert!(stdout.contains("(running already)"), "{stdout}");

    // brood ls: both, with name, source, and state.
    let (ok, stdout, stderr) = scratch.brood(&["ls"]);
    assert!(ok, "brood ls failed: {stderr}");
    for (name, source) in [(&alpha_name, &alpha), (&beta_name, &beta)] {
        let line = stdout
            .lines()
            .find(|l| l.contains(name.as_str()))
            .unwrap_or_else(|| panic!("{name} missing from brood ls: {stdout}"));
        assert!(line.contains("running"), "{line}");
        assert!(line.contains(&source.display().to_string()), "{line}");
    }

    // brood use, then brood ping without a container: the Workspace chosen answers.
    for (name, user) in [(&beta_name, "root"), (&alpha_name, "vscode")] {
        let (ok, _, stderr) = scratch.brood(&["use", name]);
        assert!(ok, "brood use {name} failed: {stderr}");
        let (ok, stdout, stderr) = scratch.brood(&["ping"]);
        assert!(ok, "brood ping after use {name} failed: {stderr}");
        assert!(
            stdout.contains(&format!("user:     {user}")),
            "{name}: {stdout}"
        );
    }

    // The folder lies at /workspaces/<name>, with the environment of the definition, and
    // `${containerEnv:...}` read from the container's own.
    // Verifies: API-container-env-in-remote-env G-24
    // The shell starts in the Workspace's folder.
    let shown = scratch.shell(
        "echo \"[$(cat marker) $BROOD_A $BROOD_B ${BROOD_C-unset} $BROOD_D] [$(pwd)]\"; exit\n",
    );
    assert!(
        shown.contains(&format!("[here a /workspaces/{alpha_name} unset a-dflt]")),
        "{shown}"
    );
    assert!(
        shown.contains(&format!("[/workspaces/{alpha_name}]")),
        "{shown}"
    );

    // Another folder of the same name is refused, naming the Workspace that has it.
    let twin = scratch.definition("b", &alpha_name, "debian:bookworm-slim");
    let (ok, _, stderr) = scratch.up(&twin);
    assert!(
        !ok,
        "brood up started a second Workspace named {alpha_name}"
    );
    assert!(
        stderr.contains(&format!(
            "a Workspace named '{alpha_name}' already exists, from {}",
            alpha.display()
        )),
        "{stderr}"
    );
}

/// The labels of the Workspace `name`'s container.
fn labels_of(name: &str) -> std::collections::HashMap<String, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let docker = Docker::connect_with_defaults().unwrap();
        let label = format!("brood.workspace={name}");
        let filters = std::collections::HashMap::from([("label", vec![label.as_str()])]);
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&filters)
            .build();
        let containers = docker.list_containers(Some(options)).await.unwrap();
        containers
            .into_iter()
            .next()
            .and_then(|c| c.labels)
            .unwrap_or_default()
    })
}

/// The sources the engine names for the mounts at `target` of the Workspace `name`'s container.
fn mount_sources_of(name: &str, target: &str) -> Vec<String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let docker = Docker::connect_with_defaults().unwrap();
        let label = format!("brood.workspace={name}");
        let filters = std::collections::HashMap::from([("label", vec![label.as_str()])]);
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&filters)
            .build();
        let containers = docker.list_containers(Some(options)).await.unwrap();
        containers
            .into_iter()
            .flat_map(|c| c.mounts.unwrap_or_default())
            .filter(|m| m.destination.as_deref() == Some(target))
            .filter_map(|m| m.source)
            .collect()
    })
}

#[test]
#[ignore = "needs a container engine"]
fn a_feature_is_installed_once_into_a_derived_image_and_a_lockfile_pins_its_digest() {
    const GH: &str = "ghcr.io/devcontainers/features/github-cli:1";
    // The digest of the GitHub CLI Feature 1.0.13, older than what the tag `1` names.
    const OLD: &str = "sha256:13b301a039ce9e0bb07d45ea0c106c946cfff01c3b9844bbec6b0c7bacba8de3";
    let scratch = Scratch::new("feature");
    // Asked for gh, Brood would bring it itself and leave the Feature out
    // (OPS-programs-installed-from-host-copies §12).
    let up = |folder: &Path| {
        let folder = folder.to_str().unwrap();
        scratch.brood(&["up", "--no-claude", "--no-gh", "--logins", "none", folder])
    };
    let pid = std::process::id();
    let definition = format!(
        r#"{{
            "image": "mcr.microsoft.com/devcontainers/base:debian",
            "remoteUser": "vscode",
            "features": {{ "{GH}": {{}} }}
        }}"#
    );
    let first_name = format!("brood-it-gh1-{pid}");
    let second_name = format!("brood-it-gh2-{pid}");
    let first = scratch.definition_of("a", &first_name, &definition);
    let second = scratch.definition_of("b", &second_name, &definition);

    // The first Workspace runs with gh on its user's PATH.
    let (ok, _, stderr) = up(&first);
    assert!(ok, "brood up with the Feature failed: {stderr}");
    let (ok, _, stderr) = scratch.brood(&["use", &first_name]);
    assert!(ok, "brood use failed: {stderr}");
    let shown = scratch.shell("echo \"[$(id -un) $(command -v gh)]\"; exit\n");
    assert!(
        shown.contains("[vscode /") && shown.contains("/gh]"),
        "{shown}"
    );
    let installed = labels_of(&first_name)["brood.features"].clone();
    assert!(installed.contains("github-cli@sha256:"), "{installed}");

    // An equal definition starts from the same image and installs nothing again.
    let (ok, _, stderr) = up(&second);
    assert!(ok, "brood up of the second folder failed: {stderr}");
    assert!(stderr.contains("fetching-feature"), "{stderr}");
    assert!(!stderr.contains("installing-feature"), "{stderr}");
    assert_eq!(labels_of(&second_name)["brood.features"], installed);

    // A lockfile pins the digest that is installed.
    let pinned_name = format!("brood-it-gh3-{pid}");
    let pinned = scratch.definition_of("c", &pinned_name, &definition);
    std::fs::write(
        pinned.join(".devcontainer/devcontainer-lock.json"),
        format!(
            r#"{{ "features": {{ "{GH}": {{
                "version": "1.0.13",
                "resolved": "ghcr.io/devcontainers/features/github-cli@{OLD}",
                "integrity": "{OLD}"
            }} }} }}"#
        ),
    )
    .unwrap();
    let (ok, _, stderr) = up(&pinned);
    assert!(ok, "brood up with the lockfile failed: {stderr}");
    assert_eq!(
        labels_of(&pinned_name)["brood.features"],
        format!(r#"["ghcr.io/devcontainers/features/github-cli@{OLD}"]"#)
    );
}

#[test]
#[ignore = "needs a container engine"]
fn a_dockerfile_is_built_once_and_its_workspace_runs_from_it() {
    let scratch = Scratch::new("build");
    let pid = std::process::id();
    let definition = r#"{ "build": { "dockerfile": "Dockerfile" } }"#;
    let dockerfile = "FROM debian:bookworm-slim\nRUN echo built-by-brood > /built\nCOPY . /ctx\n";
    let first_name = format!("brood-it-build1-{pid}");
    let second_name = format!("brood-it-build2-{pid}");
    let first = scratch.definition_of("a", &first_name, definition);
    let second = scratch.definition_of("b", &second_name, definition);
    for folder in [&first, &second] {
        let dir = folder.join(".devcontainer");
        std::fs::write(dir.join("Dockerfile"), dockerfile).unwrap();
        std::fs::write(dir.join(".dockerignore"), "notes.txt\n").unwrap();
        std::fs::write(dir.join("notes.txt"), "not for the engine\n").unwrap();
    }

    let (ok, _, stderr) = scratch.up(&first);
    assert!(ok, "brood up with a Dockerfile failed: {stderr}");
    assert!(stderr.contains("building"), "{stderr}");
    let (ok, _, stderr) = scratch.brood(&["use", &first_name]);
    assert!(ok, "brood use failed: {stderr}");
    let shown = scratch.shell("echo \"[$(cat /built)] [$(ls -A /ctx | tr '\\n' ' ')]\"; exit\n");
    assert!(shown.contains("[built-by-brood]"), "{shown}");
    // The Dockerfile in its context is copied, and what .dockerignore names is not.
    assert!(
        shown.contains("Dockerfile") && shown.contains("devcontainer.json "),
        "{shown}"
    );
    assert!(!shown.contains("notes.txt"), "{shown}");

    // The same Dockerfile and context start from the image built before.
    let (ok, _, stderr) = scratch.up(&second);
    assert!(ok, "brood up of the second folder failed: {stderr}");
    assert!(!stderr.contains("building"), "{stderr}");
}

#[test]
#[ignore = "needs a container engine"]
fn a_rebuild_replaces_the_container_with_the_cache_and_without() {
    //! Verifies: API-workspace-rebuilt-from-its-definition G-38 Q-4
    let scratch = Scratch::new("rebuild");
    let name = format!("brood-it-rebuild-{}", std::process::id());
    let definition = r#"{ "build": { "dockerfile": "Dockerfile" } }"#;
    let folder = scratch.definition_of("a", &name, definition);
    let file = folder.join(".devcontainer/Dockerfile");
    let dockerfile = "FROM debian:bookworm-slim\nRUN date +%s%N > /built\n";
    std::fs::write(&file, dockerfile).unwrap();
    std::fs::write(folder.join("work"), "mine").unwrap();
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up failed: {stderr}");
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    let built = || {
        let shown = scratch.shell("echo \"[built=$(cat /built)] [by=$(ls /by-hand)]\"; exit\n");
        let at = shown.rfind("[built=").unwrap_or_else(|| panic!("{shown}"));
        let line = shown[at..].lines().next().unwrap().to_string();
        assert!(!line.contains("$("), "{shown}");
        line
    };
    let first = built();
    scratch.shell("touch /by-hand; exit\n");
    assert_ne!(built(), first);

    let rebuild = |options: &[&str]| {
        let mut args = vec!["rebuild", &name, "--no-claude", "--force"];
        args.extend(options);
        scratch.brood(&args)
    };
    // The same image in a new container: what was made by hand is gone.
    let (ok, _, stderr) = rebuild(&[]);
    assert!(ok, "brood rebuild failed: {stderr}");
    assert!(!stderr.contains("building"), "{stderr}");
    assert_eq!(built(), first);

    let (ok, _, stderr) = rebuild(&["--no-cache"]);
    assert!(ok, "brood rebuild --no-cache failed: {stderr}");
    let anew = built();
    assert_ne!(anew, first);
    assert!(!stderr.contains("brood-replaced"), "{stderr}");

    // A build that fails leaves the container, with the cache and without.
    std::fs::write(&file, format!("{dockerfile}RUN false\n")).unwrap();
    for options in [&[] as &[&str], &["--no-cache"]] {
        let (ok, _, _) = rebuild(options);
        assert!(!ok);
        assert_eq!(built(), anew);
    }
    // So does a mount of a missing folder where the engine refuses it, as Docker does. Podman makes
    // the folder, and the new container runs. Either way a container is there.
    std::fs::write(&file, dockerfile).unwrap();
    let missing = folder.join("missing");
    let missing = missing.display();
    let mounts = format!(
        r#"{{ "build": {{ "dockerfile": "Dockerfile" }},
              "mounts": ["type=bind,source={missing},target=/missing"] }}"#
    );
    std::fs::write(folder.join(".devcontainer/devcontainer.json"), mounts).unwrap();
    let (ok, _, stderr) = rebuild(&[]);
    if ok {
        assert!(folder.join("missing").is_dir(), "{stderr}");
        built();
    } else {
        assert_eq!(built(), anew);
    }
    assert_eq!(
        std::fs::read_to_string(folder.join("work")).unwrap(),
        "mine"
    );
}

#[test]
#[ignore = "needs a container engine"]
fn a_build_takes_its_arguments_its_target_and_its_dockerignore() {
    let scratch = Scratch::new("build-args");
    let name = format!("brood-it-buildargs-{}", std::process::id());
    let folder = scratch.definition_of(
        "a",
        &name,
        r#"{ "build": { "dockerfile": "../Dockerfile", "context": ".", "target": "wanted",
                        "args": { "GREETING": "hello-from-args" } } }"#,
    );
    let dir = folder.join(".devcontainer");
    // The Dockerfile lies outside the context, beside the folder of the definition.
    std::fs::write(
        folder.join("Dockerfile"),
        "FROM debian:bookworm-slim AS base\nARG GREETING\nRUN echo \"$GREETING\" > /greeting\n\
         COPY . /ctx\nFROM base AS wanted\nRUN echo wanted > /stage\n\
         FROM base AS other\nRUN echo other > /stage\n",
    )
    .unwrap();
    std::fs::write(dir.join(".dockerignore"), "secret.txt\n").unwrap();
    std::fs::write(dir.join("secret.txt"), "not for the engine\n").unwrap();

    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up with build arguments failed: {stderr}");
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    let shown = scratch
        .shell("echo \"[$(cat /greeting)] [$(cat /stage)] [$(ls /ctx | tr '\\n' ' ')]\"; exit\n");
    assert!(shown.contains("[hello-from-args]"), "{shown}");
    assert!(shown.contains("[wanted]"), "{shown}");
    assert!(shown.contains("devcontainer.json"), "{shown}");
    assert!(
        !shown.contains("secret.txt") && !shown.contains(".brood.Dockerfile"),
        "{shown}"
    );
}

#[test]
#[ignore = "needs a container engine"]
fn a_workspace_on_the_hosts_network_starts_and_is_named() {
    let scratch = Scratch::new("host-net");
    let name = format!("brood-it-hostnet-{}", std::process::id());
    let folder = scratch.definition_of(
        "a",
        &name,
        r#"{ "image": "debian:bookworm-slim", "runArgs": [ "--network=host" ] }"#,
    );
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up on the host's network failed: {stderr}");
    assert!(stderr.contains("host-network"), "{stderr}");
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    // The container is in the host's network namespace, which the kernel names by a number. The
    // interfaces in it come and go with the containers of the tests that run beside this one.
    let shown = scratch.shell("echo \"[$(readlink /proc/self/ns/net)]\"; exit\n");
    let host = std::fs::read_link("/proc/self/ns/net").unwrap();
    assert!(
        shown.contains(&format!("[{}]", host.display())),
        "{shown} / {host:?}"
    );
}

#[test]
#[ignore = "needs a container engine"]
fn a_mount_of_dots_after_a_link_into_the_home_never_binds_the_home() {
    // Verifies: SEC-home-reached-by-named-folders
    // The Workspace folder holds a link `l` to a folder in the home. Its text `<folder>/l/..`
    // names the Workspace folder; the kernel follows `l` first and names the folder that holds
    // the link's target, in the home. Each engine's start records which of them it binds. On
    // 2026-12-25, before the home's rule judged a source as the kernel resolves it, Kiri 0.3.0
    // bound the home's folder; Docker and Podman bound the Workspace folder.
    let scratch = Scratch::new("dots-link");
    let name = format!("brood-it-dotslink-{}", std::process::id());
    let folder = scratch.definition_of(
        "a",
        &name,
        r#"{ "image": "debian:bookworm-slim",
            "mounts": [ "type=bind,source=${localWorkspaceFolder}/l/..,target=/probe" ] }"#,
    );
    std::fs::write(folder.join("workspace-marker"), "").unwrap();
    let secret = scratch.root.join("home/secret");
    std::fs::create_dir_all(secret.join("inner")).unwrap();
    std::fs::write(secret.join("home-marker"), "").unwrap();
    std::os::unix::fs::symlink(secret.join("inner"), folder.join("l")).unwrap();

    let (ok, _, stderr) = scratch.up(&folder);
    if !ok {
        eprintln!(
            "record: the start of {}/l/.. was refused: {stderr}",
            folder.display()
        );
        assert!(stderr.contains("lies in the home"), "{stderr}");
        assert!(stderr.contains("/probe"), "{stderr}");
        return;
    }
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    let shown = scratch.shell("echo \"[$(ls -A /probe | tr '\\n' ' ')]\"; exit\n");
    eprintln!(
        "record: the engine names the source {:?}; the container sees at /probe: {shown}",
        mount_sources_of(&name, "/probe")
    );
    assert!(
        !shown.contains("home-marker"),
        "the home's folder was bound: {shown}"
    );
    assert!(shown.contains("workspace-marker"), "{shown}");
}

#[test]
#[ignore = "needs a container engine"]
fn the_run_args_reach_the_container() {
    let scratch = Scratch::new("run-args");
    let name = format!("brood-it-runargs-{}", std::process::id());
    let folder = scratch.definition_of(
        "a",
        &name,
        r#"{ "image": "debian:bookworm-slim", "runArgs": [
            "--add-host=host.docker.internal:host-gateway", "--hostname", "hivevm-test",
            "--pids-limit=4096", "--tmpfs", "/scratch:mode=1777",
            "--memory=256m", "--memory-swap=512m", "--cpus=0.5" ] }"#,
    );
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up with run arguments failed: {stderr}");
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    // The limits read in the container's own cgroup (API-run-args-named-or-refused).
    // Verifies: API-run-args-named-or-refused G-23
    let shown = scratch.shell(
        "echo \"[$(hostname)] [$(stat -c %a /scratch)] \
         [$(grep -c host.docker.internal /etc/hosts)] \
         [$(cat /sys/fs/cgroup/memory.max 2>/dev/null || echo v1)] \
         [$(cat /sys/fs/cgroup/cpu.max 2>/dev/null || echo v1)]\"; exit\n",
    );
    assert!(shown.contains("[hivevm-test]"), "{shown}");
    assert!(shown.contains("[1777]"), "{shown}");
    assert!(shown.contains("[1]"), "{shown}");
    // Under cgroup v1 the container has no files of cgroup v2 to read the limits from.
    let v2 = !shown.contains("[v1]");
    if v2 {
        assert!(shown.contains("[268435456]"), "{shown}");
        assert!(shown.contains("[50000 100000]"), "{shown}");
    }

    // brood stats reads the Workspace's use, its peaks, and its limit of CPUs.
    // Verifies: API-workspace-usage G-29
    let (ok, stdout, stderr) = scratch.brood(&["stats", &name]);
    assert!(ok, "brood stats failed: {stderr}");
    if v2 {
        assert!(stdout.contains("cpus:      0.50 at most"), "{stdout}");
    }
    assert!(stdout.contains("of 256.0 MiB"), "{stdout}");
    let (ok, stdout, stderr) = scratch.brood(&["stats"]);
    assert!(ok, "brood stats of all failed: {stderr}");
    assert!(stdout.contains(&name), "{stdout}");
}

#[test]
#[ignore = "needs a container engine"]
fn the_remote_user_runs_a_program_from_a_tmpfs_as_its_flags_say() {
    // Verifies: API-run-args-named-or-refused
    // A step of Q-4's checklist, since the engines take different flags by default: Docker noexec,
    // Podman exec. With both named, one of them decides on each engine.
    let scratch = Scratch::new("tmpfs");
    let name = format!("brood-it-tmpfs-{}", std::process::id());
    let folder = scratch.definition_of(
        "a",
        &name,
        r#"{ "image": "mcr.microsoft.com/devcontainers/base:debian", "remoteUser": "vscode",
            "runArgs": [ "--tmpfs", "/tmp:rw,exec,nosuid,nodev,mode=1777",
                         "--tmpfs", "/data:noexec,mode=1777" ] }"#,
    );
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up with a tmpfs failed: {stderr}");
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    let shown = scratch.shell(
        "echo \"[$(id -un)] [$(cp /bin/echo /tmp/say && /tmp/say ran on a tmpfs)] \
         [$(cp /bin/echo /data/say && { /data/say ran || echo kept from running; })]\"; \
         grep -E ' /(tmp|data) ' /proc/mounts; exit\n",
    );
    eprintln!("checklist: a tmpfs with exec and one with noexec: {shown}");
    assert!(shown.contains(" /tmp tmpfs "), "{shown}");
    assert!(shown.contains("[vscode]"), "{shown}");
    assert!(shown.contains("[ran on a tmpfs]"), "{shown}");
    assert!(shown.contains("[kept from running]"), "{shown}");
}

#[test]
#[ignore = "needs a container engine"]
fn features_install_with_their_options_and_their_environment_reaches_the_workspace() {
    let scratch = Scratch::new("rust");
    let name = format!("brood-it-rust-{}", std::process::id());
    let folder = scratch.definition_of(
        "a",
        &name,
        r#"{
            "image": "mcr.microsoft.com/devcontainers/base:debian",
            "remoteUser": "vscode",
            "features": {
                "ghcr.io/devcontainers/features/rust:1": { "version": "1.85" },
                "ghcr.io/devcontainers/features/github-cli:1": {}
            }
        }"#,
    );
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up with the Rust Feature failed: {stderr}");
    // The Rust Feature asks for capAdd and securityOpt, which brood names and does not apply.
    assert!(stderr.contains("not-applied"), "{stderr}");
    assert!(stderr.contains("capAdd SYS_PTRACE"), "{stderr}");
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    // The option chose the release; the Feature's containerEnv reaches the Workspace's processes.
    let shown = scratch.shell(
        "echo \"[$CARGO_HOME $(rustc --version | cut -d' ' -f2) $(command -v gh)]\"; exit\n",
    );
    assert!(shown.contains("[/usr/local/cargo 1.85."), "{shown}");
    assert!(shown.contains("/gh]"), "{shown}");
}

#[test]
#[ignore = "needs a container engine"]
fn brood_starts_its_own_repository_with_its_tools_and_its_hooks_setting() {
    let scratch = Scratch::new("itself");
    let name = format!("brood-it-self-{}", std::process::id());
    // The tracked files of this repository at HEAD in a fresh repository, owned by the user who
    // runs the test, so that the hooks setting lands in no checkout of the user's.
    let folder = scratch.root.join("a").join(&name);
    std::fs::create_dir_all(&folder).unwrap();
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let copied = Command::new("sh")
        .arg("-c")
        .arg("git -C \"$1\" archive HEAD | tar -x -C \"$2\" && git -C \"$2\" init -q")
        .args(["-", repository.to_str().unwrap(), folder.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(copied.success());

    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up of brood's own repository failed: {stderr}");
    assert!(
        stderr.contains("shutdownAction of the definition, which brood does not act on"),
        "{stderr}"
    );
    assert!(
        stderr.contains("hostRequirements.storage of the definition"),
        "{stderr}"
    );
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    // The tools answer, the remote user writes into the folder, and postStartCommand set the
    // hooks. The shell starts in the user's home, so it changes into the Workspace's folder.
    let shown = scratch.shell(&format!(
        "cd /workspaces/{name} && gh --version | head -n1; command -v nuc; cargo --version; \
         touch written && echo wrote; echo \"[$(git config core.hooksPath)]\"; exit\n"
    ));
    assert!(shown.contains("gh version"), "{shown}");
    // The terminal ends its lines with CR LF, so a line is compared without its end.
    assert!(
        shown.lines().any(|l| l.trim_end().ends_with("/nuc")),
        "{shown}"
    );
    assert!(shown.contains("cargo 1."), "{shown}");
    assert!(shown.contains("wrote"), "{shown}");
    assert!(shown.contains("[.githooks]"), "{shown}");
    // The file lies in the host's folder, owned by the host's user.
    let written = std::fs::metadata(folder.join("written")).expect("the file in the folder");
    assert_eq!(
        std::os::unix::fs::MetadataExt::uid(&written),
        std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(&folder).unwrap())
    );
}

/// The image config of the Workspace `name`'s image, and of `base`: entrypoint, command, and
/// environment of each.
type ImageConfig = (Vec<String>, Vec<String>, Vec<String>);

fn image_configs(name: &str, base: &str) -> (ImageConfig, ImageConfig) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let docker = Docker::connect_with_defaults().unwrap();
        let label = format!("brood.workspace={name}");
        let filters = std::collections::HashMap::from([("label", vec![label.as_str()])]);
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&filters)
            .build();
        let container = docker.list_containers(Some(options)).await.unwrap()[0]
            .id
            .clone()
            .unwrap();
        let image = docker
            .inspect_container(&container, None)
            .await
            .unwrap()
            .config
            .unwrap()
            .image
            .unwrap();
        let config_of = |inspect: bollard::models::ImageInspect| {
            let config = inspect.config.unwrap_or_default();
            (
                config.entrypoint.unwrap_or_default(),
                config.cmd.unwrap_or_default(),
                config.env.unwrap_or_default(),
            )
        };
        (
            config_of(docker.inspect_image(&image).await.unwrap()),
            config_of(docker.inspect_image(base).await.unwrap()),
        )
    })
}

#[test]
#[ignore = "needs a container engine"]
fn a_derived_image_keeps_the_base_config_and_the_workspace_writes_as_the_host_user() {
    // Q-4's checklist, on whichever engine DOCKER_HOST names: the CI runs it on Docker, on
    // rootful Podman, and on rootless Podman.
    let scratch = Scratch::new("engine");
    let name = format!("brood-it-engine-{}", std::process::id());
    let base = "mcr.microsoft.com/devcontainers/base:debian";
    let folder = scratch.definition_of(
        "a",
        &name,
        &format!(
            r#"{{
                "image": "{base}",
                "remoteUser": "vscode",
                "containerEnv": {{ "BROOD_PROBE": "yes" }},
                "features": {{ "ghcr.io/devcontainers/features/github-cli:1": {{}} }}
            }}"#
        ),
    );
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up failed: {stderr}");
    let (derived, original) = image_configs(&name, base);
    eprintln!(
        "checklist: derived entrypoint {:?} command {:?}",
        derived.0, derived.1
    );
    assert_eq!(derived.0, original.0, "the entrypoint changed");
    assert_eq!(derived.1, original.1, "the command changed");
    // The base's environment holds at least its PATH, so the comparison decides something even
    // where the base names no entrypoint and no command.
    assert!(
        !original.2.is_empty(),
        "the base image names no environment"
    );
    for pair in &original.2 {
        assert!(derived.2.contains(pair), "{pair} is lost: {:?}", derived.2);
    }

    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    let shown = scratch.shell(&format!(
        "cd /workspaces/{name} && touch written && echo \"[$BROOD_PROBE $(id -un)]\"; exit\n"
    ));
    assert!(shown.contains("[yes vscode]"), "{shown}");
    let owner = std::os::unix::fs::MetadataExt::uid(
        &std::fs::metadata(folder.join("written")).expect("the file in the folder"),
    );
    let host = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(&folder).unwrap());
    eprintln!("checklist: the written file's owner on the host is {owner}, the host user {host}");
    assert_eq!(owner, host, "the file belongs to another user on the host");
}

#[test]
#[ignore = "needs a container engine"]
fn a_workspace_writes_into_its_host_folder_under_selinux() {
    // Verifies: SEC-selinux-off-and-no-relabel
    // The step of Q-4's checklist that scripts/check-integration.sh runs where the engine names
    // SELinux. A container that binds the folder without `label=disable` must fail to write into
    // it, so that the pass proves the engine enforces SELinux, not only reports it.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let docker = Docker::connect_with_defaults().unwrap();
    let options = runtime
        .block_on(docker.info())
        .unwrap()
        .security_options
        .unwrap_or_default();
    if !options
        .iter()
        .any(|o| o.split(',').next() == Some("name=selinux"))
    {
        eprintln!(
            "checklist: the engine names no SELinux in {options:?}, nothing to write under it"
        );
        return;
    }
    let scratch = Scratch::new("selinux");
    let name = format!("brood-it-selinux-{}", std::process::id());
    let base = "mcr.microsoft.com/devcontainers/base:debian";
    let folder = scratch.definition("a", &name, base);
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up failed: {stderr}");
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    let shown = scratch.shell(&format!(
        "cd /workspaces/{name} && touch written && echo \"[written]\"; exit\n"
    ));
    assert!(shown.contains("[written]"), "{shown}");
    assert!(
        folder.join("written").exists(),
        "no file in the host folder"
    );

    let denied = runtime.block_on(write_without_label_disable(&docker, base, &folder));
    eprintln!("checklist: a container without label=disable exited {denied} on its write");
    assert_ne!(
        denied, 0,
        "a container without label=disable wrote into the host folder"
    );
    assert!(
        !folder.join("denied").exists(),
        "a container without label=disable wrote into the host folder"
    );
}

/// Runs a container of `image` that binds `folder` without `label=disable` and writes into it,
/// removes it, and returns its exit code.
async fn write_without_label_disable(docker: &Docker, image: &str, folder: &Path) -> i64 {
    use bollard::models::{ContainerCreateBody, HostConfig};
    use futures_util::StreamExt;
    let body = ContainerCreateBody {
        image: Some(image.into()),
        entrypoint: Some(vec!["touch".into(), "/probe/denied".into()]),
        host_config: Some(HostConfig {
            binds: Some(vec![format!("{}:/probe", folder.display())]),
            ..Default::default()
        }),
        ..Default::default()
    };
    let probe = Probe(
        docker
            .create_container(None, body)
            .await
            .expect("create")
            .id,
    );
    let id = &probe.0;
    docker.start_container(id, None).await.expect("start");
    match docker.wait_container(id, None).next().await {
        Some(Ok(r)) => r.status_code,
        Some(Err(bollard::errors::Error::DockerContainerWaitError { code, .. })) => code,
        other => panic!("no exit of {id}: {other:?}"),
    }
}

/// A container of a test's own, removed when it is dropped, a step that panicked included.
struct Probe(String);

impl Drop for Probe {
    fn drop(&mut self) {
        let id = self.0.clone();
        // A thread of its own, since the test's runtime cannot block on the removal.
        let _ = std::thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            runtime.block_on(async {
                if let Ok(docker) = Docker::connect_with_defaults() {
                    let options = RemoveContainerOptionsBuilder::new().force(true).build();
                    let _ = docker.remove_container(&id, Some(options)).await;
                }
            });
        })
        .join();
    }
}

/// Stops the container of the Workspace `name`.
fn stop(name: &str) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let docker = Docker::connect_with_defaults().unwrap();
        let label = format!("brood.workspace={name}");
        let filters = std::collections::HashMap::from([("label", vec![label.as_str()])]);
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&filters)
            .build();
        for container in docker.list_containers(Some(options)).await.unwrap() {
            let id = container.id.unwrap();
            docker
                .stop_container(&id, None::<bollard::query_parameters::StopContainerOptions>)
                .await
                .unwrap();
        }
    });
}

#[test]
#[ignore = "needs a container engine"]
fn lifecycle_commands_run_at_their_moments_and_a_failing_one_is_named() {
    let scratch = Scratch::new("lifecycle");
    let name = format!("brood-it-life-{}", std::process::id());
    let folder = scratch.definition_of(
        "a",
        &name,
        r#"{
            "image": "mcr.microsoft.com/devcontainers/base:debian",
            "remoteUser": "vscode",
            "initializeCommand": "echo host > ran-on-host",
            "onCreateCommand": ["sh", "-c", "id -un > /tmp/on-create"],
            "postCreateCommand": {
                "a": "echo a >> /tmp/post-create",
                "b": ["sh", "-c", "echo b >> /tmp/post-create"]
            },
            "postStartCommand": "echo start >> /tmp/post-start"
        }"#,
    );
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up with lifecycle commands failed: {stderr}");
    assert!(
        stderr.contains("running-command postCreateCommand a"),
        "{stderr}"
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("ran-on-host")).unwrap(),
        "host\n"
    );
    let (ok, _, stderr) = scratch.brood(&["use", &name]);
    assert!(ok, "brood use failed: {stderr}");
    let counts = "echo \"[$(cat /tmp/on-create) $(wc -l < /tmp/post-create) $(wc -l < /tmp/post-start)]\"; exit\n";
    let shown = scratch.shell(counts);
    assert!(shown.contains("[vscode 2 1]"), "{shown}");

    // Stopped and brought up again: the start command runs, the create commands do not.
    let (ok, stdout, stderr) = scratch.brood(&["stop", &name, "--force"]);
    assert!(ok, "brood stop failed: {stderr}");
    assert!(
        stdout.contains(&format!("stopped workspace {name}")),
        "{stdout}"
    );
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up of the stopped Workspace failed: {stderr}");
    let shown = scratch.shell(counts);
    assert!(shown.contains("[vscode 2 2]"), "{shown}");

    // A command that fails ends brood up, naming it and its status.
    let failing_name = format!("brood-it-fail-{}", std::process::id());
    let failing = scratch.definition_of(
        "b",
        &failing_name,
        r#"{ "image": "debian:bookworm-slim", "postCreateCommand": "exit 7" }"#,
    );
    let (ok, _, stderr) = scratch.up(&failing);
    assert!(!ok, "brood up accepted a failing postCreateCommand");
    assert!(
        stderr.contains("the postCreateCommand ended with 7"),
        "{stderr}"
    );
}

#[test]
#[ignore = "needs a container engine"]
fn brood_daemon_serves_a_workspace_port_after_brood_up_ended() {
    //! Verifies: API-daemon-exposes-app-ports G-19
    use std::io::{Read, Write};
    const PORT: u16 = 18767;
    let scratch = Scratch::new("daemon");
    let name = format!("brood-it-daemon-{}", std::process::id());
    let folder = scratch.definition_of(
        "a",
        &name,
        &format!(
            r#"{{
                "image": "python:3.12-slim",
                "forwardPorts": [{PORT}],
                "postStartCommand": "cd /tmp && echo held-by-the-daemon > index.html && setsid python3 -m http.server {PORT} > /dev/null 2>&1 < /dev/null &"
            }}"#
        ),
    );
    // brood up starts the daemon where none runs, and ends.
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up failed: {stderr}");

    let mut page = String::new();
    for _ in 0..60 {
        page.clear();
        if let Ok(mut socket) = std::net::TcpStream::connect(("127.0.0.1", PORT)) {
            socket
                .write_all(b"GET /index.html HTTP/1.0\r\nHost: localhost\r\n\r\n")
                .unwrap();
            let _ = socket.read_to_string(&mut page);
            if page.contains("held-by-the-daemon") {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    assert!(page.contains("held-by-the-daemon"), "{page}");
    let (ok, status, stderr) = scratch.brood(&["daemon", "status"]);
    assert!(ok, "{stderr}");
    assert!(
        status.contains(&format!("{name}: forwarding http://127.0.0.1:{PORT}")),
        "{status}"
    );

    // The Workspace stops: the daemon closes its host port.
    stop(&name);
    let mut freed = false;
    for _ in 0..60 {
        if std::net::TcpListener::bind(("127.0.0.1", PORT)).is_ok() {
            freed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    assert!(
        freed,
        "the daemon kept the host port of a stopped Workspace"
    );
}

#[test]
#[ignore = "needs a container engine"]
fn brood_forward_finds_a_port_a_process_opens_and_serves_it_under_its_label() {
    //! Verifies: API-daemon-exposes-app-ports G-18
    use std::io::{BufRead, BufReader, Read, Write};
    const PORT: u16 = 18766;
    let scratch = Scratch::new("found");
    let name = format!("brood-it-found-{}", std::process::id());
    // No forwardPorts: the server starts after brood forward, and is found.
    let folder = scratch.definition_of(
        "a",
        &name,
        &format!(
            r#"{{
                "image": "python:3.12-slim",
                "portsAttributes": {{ "{PORT}": {{ "label": "web" }} }},
                "postStartCommand": "cd /tmp && echo found-by-brood > index.html && (sleep 3; setsid python3 -m http.server {PORT} > /dev/null 2>&1 < /dev/null) &"
            }}"#
        ),
    );
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up failed: {stderr}");

    let mut forward = scratch
        .command()
        .args(["forward", &name])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run brood forward");
    let mut lines = BufReader::new(forward.stdout.take().unwrap()).lines();
    let line = lines
        .find(|l| {
            l.as_ref()
                .is_ok_and(|l| l.contains(&format!("port {PORT} ")))
        })
        .and_then(Result::ok)
        .unwrap_or_else(|| {
            let _ = forward.kill();
            let mut stderr = String::new();
            let _ = forward.stderr.take().unwrap().read_to_string(&mut stderr);
            panic!("brood forward named no port {PORT}: {stderr}");
        });
    assert!(line.contains("(web, found)"), "{line}");
    let host: u16 = line
        .split("127.0.0.1:")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("no host port in: {line}"));

    let mut page = String::new();
    for _ in 0..20 {
        page.clear();
        if let Ok(mut socket) = std::net::TcpStream::connect(("127.0.0.1", host)) {
            socket
                .write_all(b"GET /index.html HTTP/1.0\r\nHost: localhost\r\n\r\n")
                .unwrap();
            let _ = socket.read_to_string(&mut page);
            if page.contains("found-by-brood") {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    let _ = forward.kill();
    let _ = forward.wait();
    stop(&name);
    assert!(page.contains("found-by-brood"), "{page}");
}

#[test]
#[ignore = "needs a container engine"]
fn brood_forward_serves_a_workspace_port_on_the_host_until_the_workspace_stops() {
    use std::io::{BufRead, BufReader, Read, Write};
    const PORT: u16 = 18765;
    let scratch = Scratch::new("forward");
    let name = format!("brood-it-fwd-{}", std::process::id());
    let folder = scratch.definition_of(
        "a",
        &name,
        &format!(
            r#"{{
                "image": "python:3.12-slim",
                "forwardPorts": [{PORT}],
                "postStartCommand": "cd /tmp && echo hello-from-brood > index.html && setsid python3 -m http.server {PORT} > /dev/null 2>&1 < /dev/null &"
            }}"#
        ),
    );
    let (ok, _, stderr) = scratch.up(&folder);
    assert!(ok, "brood up failed: {stderr}");

    let mut forward = scratch
        .command()
        .args(["forward", &name])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run brood forward");
    let mut lines = BufReader::new(forward.stdout.take().unwrap()).lines();
    let first = lines.next().and_then(Result::ok).unwrap_or_else(|| {
        let mut stderr = String::new();
        let _ = forward.stderr.take().unwrap().read_to_string(&mut stderr);
        panic!("brood forward ended at once: {stderr}");
    });
    assert!(
        first.contains(&format!("http://127.0.0.1:{PORT}")),
        "{first}"
    );

    // The server in the Workspace answers on the host's loopback; it may still be starting.
    let mut page = String::new();
    for _ in 0..30 {
        page.clear();
        if let Ok(mut socket) = std::net::TcpStream::connect(("127.0.0.1", PORT)) {
            socket
                .write_all(b"GET /index.html HTTP/1.0\r\nHost: localhost\r\n\r\n")
                .unwrap();
            let _ = socket.read_to_string(&mut page);
            if page.contains("hello-from-brood") {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    assert!(page.contains("hello-from-brood"), "{page}");

    // The Workspace stops: brood forward ends, and the host port is free again.
    stop(&name);
    let mut ended = None;
    for _ in 0..60 {
        if let Some(status) = forward.try_wait().unwrap() {
            ended = Some(status);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    if ended.is_none() {
        let _ = forward.kill();
    }
    let mut rest = String::new();
    let _ = forward.stderr.take().unwrap().read_to_string(&mut rest);
    assert!(
        ended.is_some(),
        "brood forward kept running after the stop: {rest}"
    );
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", PORT)).is_ok(),
        "the host port stayed open"
    );
}
