//! `brood claude` and `brood up --isolate-claude` against a real engine, with a stub of the
//! `claude` command in the Workspace and a host home of the test's own, so that the user's own
//! `~/.claude` is never touched. Run by scripts/check-integration.sh, which builds the server
//! binaries and sets BROOD_SERVER_DIR.
//! Verifies: G-8 SEC-claude-config-shared-by-default

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use bollard::Docker;
use bollard::query_parameters::{ListContainersOptionsBuilder, RemoveContainerOptionsBuilder};

/// The stub: it names its arguments, its folder, and the files of the configuration it sees,
/// then ends with 7.
const STUB: &str = "#!/bin/sh\n\
                    printf 'stub[%s] in %s sees [%s]\\n' \"$*\" \"$(pwd)\" \
                    \"$(ls -A \"${CLAUDE_CONFIG_DIR:-$HOME/.claude}\" 2>/dev/null | tr '\\n' ' ')\"\n\
                    exit 7\n";

/// A folder of its own for one test, removed at the end with every Workspace started from it.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(case: &str) -> Self {
        let root = std::env::temp_dir().join(format!("brood-cl-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("state")).unwrap();
        // The host's configuration, with a file isolation must keep out.
        std::fs::create_dir_all(root.join("home/.claude")).unwrap();
        std::fs::write(root.join("home/.claude/host-secret"), "secret\n").unwrap();
        let stub = root.join("stub");
        std::fs::create_dir_all(&stub).unwrap();
        std::fs::write(stub.join("claude"), STUB).unwrap();
        std::fs::set_permissions(stub.join("claude"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        Self { root }
    }

    /// A folder `<root>/src/<name>` whose Dev Container mounts the stub into the login PATH,
    /// and the host's `~/.claude` where `share` asks for it.
    fn definition(&self, name: &str, share: bool) -> PathBuf {
        let folder = self.root.join("src").join(name);
        std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
        let shared = if share {
            r#""source=${localEnv:HOME}/.claude,target=/root/.claude,type=bind","#
        } else {
            ""
        };
        let text = format!(
            r#"{{
                "image": "debian:bookworm-slim",
                "mounts": [
                    {shared}
                    "source={},target=/usr/local/bin,type=bind,readonly"
                ]
            }}"#,
            self.root.join("stub").display()
        );
        std::fs::write(folder.join(".devcontainer/devcontainer.json"), text).unwrap();
        folder
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_brood"));
        command
            .args(args)
            .env("XDG_STATE_HOME", self.root.join("state"))
            .env("HOME", self.root.join("home"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .stdin(Stdio::null());
        command
    }

    /// Runs `brood <args>` and returns its status, standard output, and standard error.
    fn brood(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let output = self.command(args).output().expect("run brood");
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    fn host_config(&self) -> PathBuf {
        self.root.join("home/.claude")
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
                for (id, source) in workspaces(&docker).await {
                    if source.starts_with(&root) {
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

/// The Workspaces' containers: their ids and sources.
async fn workspaces(docker: &Docker) -> Vec<(String, String)> {
    let filters = std::collections::HashMap::from([("label", vec!["brood.workspace"])]);
    let options = ListContainersOptionsBuilder::new()
        .all(true)
        .filters(&filters)
        .build();
    docker
        .list_containers(Some(options))
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| {
            let source = c.labels.as_ref()?.get("brood.source")?.clone();
            Some((c.id?, source))
        })
        .collect()
}

/// The bind mounts of the Workspace from `folder`: each source and target.
fn mounts_of(folder: &Path) -> Vec<(String, String)> {
    let folder = std::fs::canonicalize(folder).unwrap().display().to_string();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let docker = Docker::connect_with_defaults().expect("engine");
            let (id, _) = workspaces(&docker)
                .await
                .into_iter()
                .find(|(_, source)| *source == folder)
                .expect("the Workspace's container");
            docker
                .inspect_container(&id, None)
                .await
                .expect("inspect")
                .mounts
                .unwrap_or_default()
                .into_iter()
                .map(|m| {
                    (
                        m.source.unwrap_or_default(),
                        m.destination.unwrap_or_default(),
                    )
                })
                .collect()
        })
}

#[test]
#[ignore = "needs a container engine"]
fn claude_runs_in_a_shared_and_in_an_isolated_workspace() {
    let scratch = Scratch::new("claude");
    let pid = std::process::id();
    let shared_name = format!("brood-cl-shared-{pid}");
    let isolated_name = format!("brood-cl-isolated-{pid}");
    let host = scratch.host_config().display().to_string();

    // Shared: the mounts are the ones the definition makes, the host's configuration among them.
    let shared = scratch.definition(&shared_name, true);
    let (status, stdout, stderr) = scratch.brood(&["up", shared.to_str().unwrap()]);
    assert_eq!(status, Some(0), "brood up shared failed: {stderr}");
    assert!(stdout.contains("claude:    shared"), "{stdout}");
    let mounts = mounts_of(&shared);
    assert!(
        mounts.contains(&(host.clone(), "/root/.claude".into())),
        "{mounts:?}"
    );
    assert_eq!(mounts.len(), 3, "{mounts:?}");

    // Headless: the result printed, Claude Code's status returned, in the Workspace's folder.
    let (status, stdout, stderr) = scratch.brood(&["claude", &shared_name, "-p", "say hi"]);
    // A prompt may start with a dash.
    let (dash, dashed, _) = scratch.brood(&["claude", &shared_name, "-p", "-v?"]);
    assert_eq!(dash, Some(7));
    assert!(dashed.contains("stub[-p -v?]"), "{dashed}");
    assert_eq!(status, Some(7), "{stdout}\n{stderr}");
    assert!(
        stdout.contains(&format!(
            "stub[-p say hi] in /workspaces/{shared_name} sees [host-secret ]"
        )),
        "{stdout}\n{stderr}"
    );

    // Interactive: the same command in a terminal of the Brood Server.
    let (status, stdout, stderr) = scratch.brood(&["claude", &shared_name, "--", "--resume"]);
    assert_eq!(status, Some(7), "{stdout}\n{stderr}");
    assert!(stdout.contains("stub[--resume]"), "{stdout}\n{stderr}");

    // Isolated: a folder of its own in place of the host's, and no host file reachable.
    let isolated = scratch.definition(&isolated_name, true);
    let (status, stdout, stderr) =
        scratch.brood(&["up", "--isolate-claude", isolated.to_str().unwrap()]);
    assert_eq!(
        status,
        Some(0),
        "brood up --isolate-claude failed: {stderr}"
    );
    assert!(stdout.contains("claude:    isolated"), "{stdout}");
    let own = scratch.root.join("state/brood/claude").join(&isolated_name);
    let mounts = mounts_of(&isolated);
    assert!(
        mounts.contains(&(own.display().to_string(), "/root/.claude".into())),
        "{mounts:?}"
    );
    assert!(
        mounts.iter().all(|(source, _)| !source.starts_with(&host)),
        "{mounts:?}"
    );
    let (status, stdout, stderr) = scratch.brood(&["claude", &isolated_name, "-p", "x"]);
    assert_eq!(status, Some(7), "{stdout}\n{stderr}");
    assert!(stdout.contains("sees []"), "{stdout}\n{stderr}");
    // Every mount is searched, the binds included; only the kernel's file systems are left out.
    let (_, stdout, stderr) = scratch.brood(&[
        "exec",
        &isolated_name,
        "--",
        "find",
        "/",
        "(",
        "-path",
        "/proc",
        "-o",
        "-path",
        "/sys",
        ")",
        "-prune",
        "-o",
        "-name",
        "host-secret",
        "-print",
    ]);
    assert!(!stdout.contains("host-secret"), "{stdout}\n{stderr}");
    // The same search finds the file where the host's configuration is shared.
    let (_, stdout, stderr) = scratch.brood(&[
        "exec",
        &shared_name,
        "--",
        "find",
        "/root",
        "-name",
        "host-secret",
    ]);
    assert!(
        stdout.contains("/root/.claude/host-secret"),
        "{stdout}\n{stderr}"
    );

    // brood ls shows which Workspace shares the host's configuration.
    let (_, stdout, _) = scratch.brood(&["ls"]);
    for (name, claude) in [(&shared_name, "shared"), (&isolated_name, "isolated")] {
        let line = stdout
            .lines()
            .find(|l| l.contains(name.as_str()))
            .unwrap_or_else(|| panic!("{name} missing from brood ls: {stdout}"));
        assert!(line.contains(claude), "{line}");
    }

    // The isolation of a Workspace cannot change once it is started.
    let (status, _, stderr) = scratch.brood(&["up", shared.to_str().unwrap(), "--isolate-claude"]);
    assert_ne!(status, Some(0));
    assert!(
        stderr.contains("was started without --isolate-claude"),
        "{stderr}"
    );
}

#[test]
fn up_isolated_refuses_a_mount_of_the_whole_home_before_the_engine() {
    let scratch = Scratch::new("home");
    let folder = scratch.root.join("src").join("alpha");
    std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
    std::fs::write(
        folder.join(".devcontainer/devcontainer.json"),
        r#"{ "image": "debian", "mounts": [ "source=${localEnv:HOME},target=/home/u,type=bind" ] }"#,
    )
    .unwrap();
    let output = scratch
        .command(&["up", "--isolate-claude", folder.to_str().unwrap()])
        .env("DOCKER_HOST", "unix:///nonexistent/brood.sock")
        .output()
        .expect("run brood");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "brood up accepted the home mount");
    assert!(
        stderr.contains("holds the host's Claude configuration"),
        "{stderr}"
    );
    assert!(!stderr.contains("container engine"), "{stderr}");
}
