//! `brood up <git-url>` against a real engine. The repositories are public but local: the test
//! makes them with the runner's git and serves them over git's plain HTTP protocol from a
//! busybox container, so that the test needs neither the internet nor someone else's
//! repository. Run by
//! scripts/check-integration.sh, which builds the server binaries and sets BROOD_SERVER_DIR.
//! Verifies: G-4 G-14 ARC-git-urls-cloned-by-helper ARC-workspace-paths-and-clone-targets
//! Verifies: ARC-images-built-from-dockerfile G-21 API-workspace-stop-keeps-container G-33

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use bollard::Docker;
use bollard::models::{ContainerCreateBody, HostConfig, Mount, MountType};
use bollard::query_parameters::{ListContainersOptionsBuilder, RemoveContainerOptionsBuilder};
use brood_core::git::{HELPER_IMAGE, VOLUME};

/// The image of the Workspaces, which also clears the volume afterwards.
const IMAGE: &str = "debian:bookworm-slim";
/// The image that serves the repositories, and probes that it does.
const SERVER: &str = "busybox:1.37";

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Runs `git <args>` on the host in `dir`, and fails the test where it fails.
fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "brood")
        .env("GIT_AUTHOR_EMAIL", "brood@example.invalid")
        .env("GIT_COMMITTER_NAME", "brood")
        .env("GIT_COMMITTER_EMAIL", "brood@example.invalid")
        .stdout(Stdio::null())
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?} failed in {}", dir.display());
}

/// A test's folder, its repositories, the container that serves them, and its Workspaces, all
/// removed at the end, with the clones in the volume.
struct Fixture {
    root: PathBuf,
    names: Vec<String>,
    server: String,
    address: String,
}

impl Fixture {
    /// Makes one repository per name, each with a `.devcontainer.json`, and serves them.
    fn new(names: &[&str]) -> Self {
        let definition = format!(r#"{{ "image": "{IMAGE}", "remoteUser": "nobody" }}"#);
        Self::with(names, &[(".devcontainer.json", &definition)])
    }

    /// The one container of the Workspace whose source is the folder `clone`.
    fn container(&self, clone: &Path) -> String {
        let source = clone.display().to_string();
        // The Backend's list, which asks again where Podman names a passing state.
        let found = runtime().block_on(async {
            let backend = brood_core::DockerBackend::connect().expect("engine");
            brood_core::Backend::list(&backend, "brood.workspace").await
        });
        let mut found = found.expect("the containers").into_iter();
        let of_clone =
            |c: &brood_core::ContainerSummary| c.labels.get("brood.source") == Some(&source);
        let container = found.find(of_clone).expect("the Workspace's container");
        assert!(!found.any(|c| of_clone(&c)), "{source} has two containers");
        container.id
    }

    /// Makes one repository per name, each holding `files` and a `README`, and serves them.
    fn with(names: &[&str], files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!("brood-git-{}", names[0]));
        let _ = std::fs::remove_dir_all(&root);
        let served = root.join("served");
        std::fs::create_dir_all(&served).unwrap();
        std::fs::create_dir_all(root.join("state")).unwrap();
        for name in names {
            let work = root.join("work").join(name);
            std::fs::create_dir_all(&work).unwrap();
            for (path, text) in files {
                std::fs::write(work.join(path), text).unwrap();
            }
            std::fs::write(work.join("README"), "first\n").unwrap();
            git(&work, &["init", "-q", "-b", "main"]);
            git(&work, &["add", "."]);
            git(&work, &["commit", "-q", "-m", "first"]);
            git(&served, &["clone", "-q", "--bare", work.to_str().unwrap()]);
            // The plain HTTP protocol reads the refs from a file this writes.
            git(&served.join(format!("{name}.git")), &["update-server-info"]);
        }
        let (server, address) = runtime().block_on(serve(&served, names[0]));
        Self {
            root,
            names: names.iter().map(|n| n.to_string()).collect(),
            server,
            address,
        }
    }

    fn url(&self, name: &str) -> String {
        format!("http://{}/{name}.git", self.address)
    }

    /// Adds a commit to the served repository `name`.
    fn commit(&self, name: &str, file: &str) {
        let work = self.root.join("work").join(name);
        std::fs::write(work.join(file), "later\n").unwrap();
        git(&work, &["add", "."]);
        git(&work, &["commit", "-q", "-m", "later"]);
        let bare = self.root.join("served").join(format!("{name}.git"));
        git(&work, &["push", "-q", bare.to_str().unwrap(), "main"]);
        git(&bare, &["update-server-info"]);
    }

    /// Runs `brood <args>` with this test's state, and a home of its own for the logins.
    fn brood(&self, args: &[&str]) -> (bool, String, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_brood"))
            .args(args)
            .env("XDG_STATE_HOME", self.root.join("state"))
            .env("HOME", self.root.join("home"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("GH_CONFIG_DIR")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_DATA_HOME")
            .stdin(Stdio::null())
            .output()
            .expect("run brood");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let (root, names, server) = (self.root.clone(), self.names.clone(), self.server.clone());
        let address = self.address.clone();
        let _ = std::thread::spawn(move || {
            runtime().block_on(async {
                let Ok(docker) = Docker::connect_with_defaults() else {
                    return;
                };
                let force = || Some(RemoveContainerOptionsBuilder::new().force(true).build());
                let _ = docker.remove_container(&server, force()).await;
                for (id, source) in workspaces(&docker).await {
                    if source.contains(&address) || source.starts_with(&root.display().to_string())
                    {
                        let _ = docker.remove_container(&id, force()).await;
                    }
                }
                let clear = names
                    .iter()
                    .map(|n| format!("/v/{n} /v/missing-{n}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                let _ = run(
                    &docker,
                    IMAGE,
                    &["sh", "-c", &format!("rm -rf {clear}")],
                    volume(),
                )
                .await;
            });
            let _ = std::fs::remove_dir_all(&root);
        })
        .join();
    }
}

fn volume() -> Mount {
    Mount {
        typ: Some(MountType::VOLUME),
        source: Some(VOLUME.into()),
        target: Some("/v".into()),
        ..Default::default()
    }
}

/// Runs `command` in a new container of `image` with `mount`, waits for it, removes it, and
/// returns its exit code and output.
async fn run(docker: &Docker, image: &str, command: &[&str], mount: Mount) -> (i64, String) {
    use futures_util::StreamExt;
    let body = ContainerCreateBody {
        image: Some(image.into()),
        entrypoint: Some(command.iter().map(|c| c.to_string()).collect()),
        host_config: Some(HostConfig {
            mounts: Some(vec![mount]),
            ..Default::default()
        }),
        ..Default::default()
    };
    let id = docker
        .create_container(None, body)
        .await
        .expect("create")
        .id;
    docker.start_container(&id, None).await.expect("start");
    let code = match docker.wait_container(&id, None).next().await {
        Some(Ok(r)) => r.status_code,
        Some(Err(bollard::errors::Error::DockerContainerWaitError { code, .. })) => code,
        other => panic!("no exit of {id}: {other:?}"),
    };
    let mut logs = docker.logs(
        &id,
        Some(
            bollard::query_parameters::LogsOptionsBuilder::new()
                .stdout(true)
                .stderr(true)
                .build(),
        ),
    );
    let mut text = String::new();
    while let Some(Ok(frame)) = logs.next().await {
        text.push_str(&String::from_utf8_lossy(&frame.into_bytes()));
    }
    let options = RemoveContainerOptionsBuilder::new().force(true).build();
    let _ = docker.remove_container(&id, Some(options)).await;
    (code, text)
}

/// Pulls `image` unless the engine holds it.
async fn pull(image: &str) {
    // The Backend's pull, which tries a broken-off stream again.
    brood_core::Backend::pull(
        &brood_core::DockerBackend::connect().expect("engine"),
        image,
    )
    .await
    .unwrap_or_else(|e| panic!("pull {image}: {e}"));
}

/// Serves the bare repositories in `served` over HTTP, and returns the container and its
/// address once the repository `first` answers.
async fn serve(served: &Path, first: &str) -> (String, String) {
    let docker = Docker::connect_with_defaults().expect("engine");
    pull(SERVER).await;
    pull(HELPER_IMAGE).await;
    let body = ContainerCreateBody {
        image: Some(SERVER.into()),
        entrypoint: Some(
            ["httpd", "-f", "-p", "8080", "-h", "/srv"]
                .map(String::from)
                .to_vec(),
        ),
        host_config: Some(HostConfig {
            mounts: Some(vec![Mount {
                typ: Some(MountType::BIND),
                source: Some(served.display().to_string()),
                target: Some("/srv".into()),
                read_only: Some(true),
                ..Default::default()
            }]),
            ..Default::default()
        }),
        ..Default::default()
    };
    let id = docker
        .create_container(None, body)
        .await
        .expect("create the server")
        .id;
    docker
        .start_container(&id, None)
        .await
        .expect("start the server");
    let inspect = docker
        .inspect_container(&id, None)
        .await
        .expect("inspect the server");
    let ip = inspect
        .network_settings
        .and_then(|n| n.networks)
        .unwrap_or_default()
        .values()
        .find_map(|n| n.ip_address.clone().filter(|ip| !ip.is_empty()))
        .expect("the server's address");
    let address = format!("{ip}:8080");
    // It serves once the repository's HEAD comes back from another container.
    let head = format!("http://{address}/{first}.git/HEAD");
    let started = Instant::now();
    loop {
        let (code, output) = run(&docker, SERVER, &["wget", "-q", "-O", "-", &head], tmpfs()).await;
        if code == 0 && output.contains("ref: refs/heads/main") {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the server did not answer at {head}: {output}"
        );
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    (id, address)
}

/// A scratch mount for a probe.
fn tmpfs() -> Mount {
    Mount {
        typ: Some(MountType::TMPFS),
        target: Some("/tmp/probe".into()),
        ..Default::default()
    }
}

/// The Workspaces' containers: their ids and sources.
async fn workspaces(docker: &Docker) -> Vec<(String, String)> {
    let filters = HashMap::from([("label", vec!["brood.workspace"])]);
    let options = ListContainersOptionsBuilder::new()
        .all(true)
        .filters(&filters)
        .build();
    docker
        .list_containers(Some(options))
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| Some((c.id?, c.labels?.get("brood.source")?.clone())))
        .collect()
}

/// Whether the volume holds the subfolder `name`.
fn volume_holds(name: &str) -> bool {
    runtime().block_on(async {
        let docker = Docker::connect_with_defaults().expect("engine");
        let (code, _) = run(
            &docker,
            IMAGE,
            &["test", "-e", &format!("/v/{name}")],
            volume(),
        )
        .await;
        code == 0
    })
}

#[test]
#[ignore = "needs a container engine"]
fn a_git_url_is_cloned_into_the_volume_and_started() {
    let pid = std::process::id();
    let (demo, other) = (format!("demo-{pid}"), format!("other-{pid}"));
    let fixture = Fixture::new(&[&demo, &other]);
    let url = fixture.url(&demo);

    // Into the volume: the clone in dc-projects/<name>, a Workspace at /workspaces/<name>.
    let (ok, stdout, stderr) = fixture.brood(&["up", "--no-claude", "--no-gh", &url]);
    assert!(ok, "brood up {url} failed: {stderr}");
    assert!(stdout.contains(&format!("workspace: {demo}")), "{stdout}");
    assert!(stdout.contains(&format!("source:    {url}")), "{stdout}");
    assert!(
        stdout.contains(&format!("folder:    /workspaces/{demo}")),
        "{stdout}"
    );
    assert!(volume_holds(&demo));
    let (ok, _, stderr) = fixture.brood(&["use", &demo]);
    assert!(ok, "{stderr}");
    // The mount holds the clone alone, given to the remote user.
    let (ok, stdout, stderr) = fixture.brood(&[
        "exec",
        "--",
        "sh",
        "-c",
        &format!("cat /workspaces/{demo}/README; ls -A /workspaces/{demo}; stat -c %U /workspaces/{demo}/README"),
    ]);
    assert!(ok, "{stderr}");
    assert!(stdout.starts_with("first\n"), "{stdout}");
    assert!(
        !stdout.contains(&other),
        "another clone is in sight: {stdout}"
    );
    assert!(stdout.trim_end().ends_with("nobody"), "{stdout}");

    // `brood rm` refuses while a Session runs, removes with --force, and keeps the clone (G-14).
    let mut running = std::process::Command::new(env!("CARGO_BIN_EXE_brood"))
        .args(["exec", "--", "sleep", "300"])
        .env("XDG_STATE_HOME", fixture.root.join("state"))
        .env("HOME", fixture.root.join("home"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("GH_CONFIG_DIR")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_DATA_HOME")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("brood exec");
    std::thread::sleep(std::time::Duration::from_secs(2));
    std::process::Command::new("kill")
        .args(["-TERM", &running.id().to_string()])
        .status()
        .unwrap();
    running.wait().unwrap();
    let (ok, _, stderr) = fixture.brood(&["stop", &demo]);
    assert!(!ok, "brood stop stopped a Workspace with a running Session");
    assert!(stderr.contains("sleep 300"), "{stderr}");
    assert!(stderr.contains("--force"), "{stderr}");
    let (ok, _, stderr) = fixture.brood(&["rm", &demo]);
    assert!(!ok, "brood rm removed a Workspace with a running Session");
    assert!(stderr.contains("sleep 300"), "{stderr}");
    assert!(stderr.contains("--force"), "{stderr}");
    let (ok, stdout, stderr) = fixture.brood(&["rm", &demo, "--force"]);
    assert!(ok, "brood rm --force failed: {stderr}");
    assert!(
        stdout.contains(&format!("removed workspace {demo}")),
        "{stdout}"
    );
    let (_, listed, _) = fixture.brood(&["ls"]);
    assert!(!listed.contains(&demo), "{listed}");
    assert!(volume_holds(&demo), "the clone went with the container");
    let (ok, _, stderr) = fixture.brood(&["exec", "--", "true"]);
    assert!(!ok);
    assert!(stderr.contains("no current Workspace"), "{stderr}");
    let (ok, _, stderr) = fixture.brood(&["rm", &format!("gone-{demo}")]);
    assert!(!ok);
    assert!(stderr.contains(&format!("gone-{demo}")), "{stderr}");

    // Again, after its container is gone and the repository moved on: the clone is reused.
    fixture.commit(&demo, "LATER");
    let (ok, stdout, stderr) = fixture.brood(&["up", "--no-claude", "--no-gh", &url]);
    assert!(ok, "brood up {url} again failed: {stderr}");
    assert!(stdout.contains("(created)"), "{stdout}");
    // The removal left no Workspace current.
    let (ok, _, stderr) = fixture.brood(&["use", &demo]);
    assert!(ok, "{stderr}");
    let (ok, stdout, stderr) = fixture.brood(&["exec", "--", "ls", &format!("/workspaces/{demo}")]);
    assert!(ok, "{stderr}");
    assert!(
        !stdout.contains("LATER"),
        "the clone was fetched or made again: {stdout}"
    );

    // A URL that does not clone fails with git's reason and leaves no subfolder.
    let missing = format!("missing-{demo}");
    let (ok, _, stderr) = fixture.brood(&["up", "--no-claude", "--no-gh", &fixture.url(&missing)]);
    assert!(!ok, "brood up cloned a repository that does not exist");
    assert!(stderr.contains("git could not clone"), "{stderr}");
    assert!(stderr.contains("fatal"), "{stderr}");
    assert!(!volume_holds(&missing));
}

#[test]
#[ignore = "needs a container engine"]
fn a_clone_in_a_host_folder_stays_a_git_urls_through_a_rebuild() {
    //! Verifies: SEC-host-access-asked-each-start API-workspace-rebuilt-from-its-definition Q-4
    let name = format!("into-{}", std::process::id());
    let fixture = Fixture::new(&[&name]);
    // The clone belongs to the host's user.
    let into = fixture.root.join("into");
    let (ok, stdout, stderr) = fixture.brood(&[
        "up",
        "--no-claude",
        "--no-gh",
        &fixture.url(&name),
        "--into",
        into.to_str().unwrap(),
    ]);
    assert!(ok, "brood up --into failed: {stderr}");
    let clone = std::fs::canonicalize(into.join(&name)).unwrap();
    assert!(
        stdout.contains(&format!("source:    {}", clone.display())),
        "{stdout}"
    );
    let readme = std::fs::metadata(clone.join("README")).expect("the clone on the host");
    assert_eq!(
        std::os::unix::fs::MetadataExt::uid(&readme),
        rustix::process::getuid().as_raw()
    );

    // A rebuild removes its running container while that is paused, which each engine must take. The
    // clone stays a Git URL's: a start by its folder runs no command on the host unasked.
    let old = fixture.container(&clone);
    let (ok, _, stderr) = fixture.brood(&["rebuild", &name, "--no-claude", "--no-gh", "--force"]);
    assert!(ok, "brood rebuild {name} failed: {stderr}");
    assert_ne!(fixture.container(&clone), old);
    let (ok, _, stderr) = fixture.brood(&["stop", &name]);
    assert!(ok, "brood stop {name} failed: {stderr}");
    let definition = format!(r#"{{ "image": "{IMAGE}", "initializeCommand": "touch RAN" }}"#);
    std::fs::write(clone.join(".devcontainer.json"), definition).unwrap();
    let (ok, _, stderr) = fixture.brood(&["up", "--no-claude", "--no-gh", clone.to_str().unwrap()]);
    assert!(!ok && stderr.contains("--allow-host-command"), "{stderr}");
    assert!(!clone.join("RAN").exists());
}

#[test]
#[ignore = "needs a container engine"]
fn a_clone_in_the_volume_builds_its_dockerfile_from_its_own_context() {
    let name = format!("built-{}", std::process::id());
    let dockerfile = format!("FROM {IMAGE}\nCOPY . /ctx\nRUN echo built-from-clone > /built\n");
    let fixture = Fixture::with(
        &[&name],
        &[
            (
                ".devcontainer.json",
                r#"{ "build": { "dockerfile": "Dockerfile" }, "remoteUser": "nobody" }"#,
            ),
            ("Dockerfile", &dockerfile),
            (".dockerignore", "README\n"),
        ],
    );
    let url = fixture.url(&name);
    let (ok, _, stderr) = fixture.brood(&["up", "--no-claude", "--no-gh", &url]);
    assert!(ok, "brood up {url} with a Dockerfile failed: {stderr}");
    assert!(stderr.contains("building"), "{stderr}");
    let (ok, _, stderr) = fixture.brood(&["use", &name]);
    assert!(ok, "{stderr}");
    let (ok, stdout, stderr) = fixture.brood(&["exec", "--", "sh", "-c", "cat /built; ls -A /ctx"]);
    assert!(ok, "{stderr}");
    assert!(stdout.starts_with("built-from-clone\n"), "{stdout}");
    assert!(stdout.contains("Dockerfile"), "{stdout}");
    assert!(!stdout.contains("README"), "{stdout}");

    // A rebuild pauses the running container while it reads the clone, and then replaces it.
    let (ok, _, stderr) = fixture.brood(&["exec", "--", "touch", "/tmp/by-hand"]);
    assert!(ok, "{stderr}");
    let (ok, _, stderr) = fixture.brood(&["rebuild", &name, "--no-claude", "--no-gh", "--force"]);
    assert!(ok, "brood rebuild {name} failed: {stderr}");
    let seen = "cat /built; ls -A /tmp";
    let (ok, stdout, stderr) = fixture.brood(&["exec", "--", "sh", "-c", seen]);
    assert!(ok, "{stderr}");
    assert!(stdout.starts_with("built-from-clone\n"), "{stdout}");
    assert!(!stdout.contains("by-hand"), "{stdout}");
}

#[test]
fn into_without_a_git_url_is_refused_before_the_engine() {
    let output = Command::new(env!("CARGO_BIN_EXE_brood"))
        .args(["up", "/tmp", "--into", "/tmp/x"])
        .env("DOCKER_HOST", "unix:///nonexistent/brood.sock")
        .output()
        .expect("run brood");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("--into clones a Git URL"), "{stderr}");
}
