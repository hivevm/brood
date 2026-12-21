//! The tracer bullet against a real container engine: `brood ping`, the Handshake and its
//! mismatch, `brood restart-server`, a Brood Server that outlives `brood` and serves every tunnel,
//! 1,000 calls on one tunnel, one Unix socket and no network port, no daemon in reach, and the
//! Brood Server in an image built from `scratch`; `brood shell`, the terminal service, in a Dev
//! Container; and the files and processes services with `brood exec`. Run by
//! scripts/check-integration.sh, which builds the server binaries and sets BROOD_SERVER_DIR and
//! BROOD_MISMATCH_SERVER_DIR.
//! Verifies: G-1 G-2 G-9 Q-1 Q-2 Q-5 API-server-relay-and-listen-ports
//! Verifies: SEC-servers-placed-and-pruned
//! Verifies: API-sessions-resume-where-stopped G-12 G-13
//! Verifies: OPS-server-built-static-beside-brood OPS-server-embedded-in-brood
//! Verifies: OPS-engines-tested-by-ci G-6 G-7

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use bollard::Docker;
use bollard::container::LogOutput;
use bollard::exec::StartExecResults;
use bollard::models::{ContainerCreateBody, ExecConfig};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, CreateImageOptionsBuilder, RemoveContainerOptionsBuilder,
    RemoveImageOptionsBuilder,
};
use brood_client::{
    ClientError, Connection, EntryKind, Event, ExitStatus, ProcessEvent, Size, Terminal,
};
use brood_core::{DockerBackend, open_tunnel, target_for};
use futures_util::StreamExt;

/// A Dev Container image with a `devcontainer.metadata` label whose remote user is `vscode`, the
/// base of the NUC template.
const DEV_CONTAINER_IMAGE: &str = "mcr.microsoft.com/devcontainers/base:debian";
/// A plain image without NUC or Dev Container metadata.
const PLAIN_IMAGE: &str = "debian:bookworm-slim";

/// The tests run one at a time: each pulls images and starts containers, and the 2 s budget of
/// `brood ping` holds only without that load beside it.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn docker() -> Docker {
    Docker::connect_with_defaults().expect("a container engine")
}

fn env_dir(name: &str) -> String {
    std::env::var(name)
        .unwrap_or_else(|_| panic!("{name} is unset; run scripts/check-integration.sh"))
}

/// A container the test removes when it ends, whatever the outcome.
struct Container {
    docker: Docker,
    id: String,
}

impl Container {
    /// Pulls `image` and starts a container of it that sleeps.
    async fn sleeping(image: &str, name: &str) -> Self {
        let docker = docker();
        brood_core::Backend::pull(
            &brood_core::DockerBackend::connect().expect("engine"),
            image,
        )
        .await
        .expect("pull the image");
        let name = format!("brood-test-{name}-{}", std::process::id());
        let body = ContainerCreateBody {
            image: Some(image.to_string()),
            cmd: Some(vec!["sleep".into(), "infinity".into()]),
            ..Default::default()
        };
        Self::create(docker, &name, body).await
    }

    async fn create(docker: Docker, name: &str, body: ContainerCreateBody) -> Self {
        let options = CreateContainerOptionsBuilder::new().name(name).build();
        let id = docker
            .create_container(Some(options), body)
            .await
            .expect("create")
            .id;
        let container = Self { docker, id };
        container
            .docker
            .start_container(&container.id, None)
            .await
            .expect("start");
        container
    }

    /// Runs a command in the container and returns its standard output.
    async fn run(&self, command: &[&str]) -> String {
        let config = ExecConfig {
            attach_stdout: Some(true),
            cmd: Some(command.iter().map(|s| s.to_string()).collect()),
            ..Default::default()
        };
        let exec = self
            .docker
            .create_exec(&self.id, config)
            .await
            .expect("exec");
        let mut out = String::new();
        if let StartExecResults::Attached { mut output, .. } = self
            .docker
            .start_exec(&exec.id, None)
            .await
            .expect("start exec")
        {
            while let Some(Ok(frame)) = output.next().await {
                if let LogOutput::StdOut { message } = frame {
                    out.push_str(&String::from_utf8_lossy(&message));
                }
            }
        }
        out
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        let (docker, id) = (self.docker.clone(), self.id.clone());
        let _ = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(runtime) = runtime {
                let options = RemoveContainerOptionsBuilder::new().force(true).build();
                let _ = runtime.block_on(docker.remove_container(&id, Some(options)));
            }
        })
        .join();
    }
}

/// An image the test removes when it ends, after the containers of it.
struct Image {
    docker: Docker,
    name: String,
}

impl Drop for Image {
    fn drop(&mut self) {
        let (docker, name) = (self.docker.clone(), self.name.clone());
        let _ = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(runtime) = runtime {
                let options = RemoveImageOptionsBuilder::new().force(true).build();
                let _ = runtime.block_on(docker.remove_image(&name, Some(options), None));
            }
        })
        .join();
    }
}

/// Runs `brood ping <container>` with the server directory given, and returns its exit status,
/// standard output, standard error, and the time it took.
fn brood_ping(container: &str, server_dir: &str) -> (bool, String, String, Duration) {
    brood(&["ping", container], server_dir)
}

/// The process id `brood ping` printed.
fn pid_of(stdout: &str) -> u32 {
    stdout
        .lines()
        .find_map(|l| l.strip_prefix("pid:"))
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or_else(|| panic!("no pid in: {stdout}"))
}

/// The process ids of the Brood Servers that run in `serve` mode in the container, once a `serve`
/// that lost the lock to a running one has ended: up to two seconds.
async fn serving(container: &Container) -> Vec<u32> {
    let mut pids = serve_processes(container).await;
    for _ in 0..20 {
        if pids.len() <= 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        pids = serve_processes(container).await;
    }
    pids
}

/// The process ids of the processes that run `brood-server serve` in the container.
async fn serve_processes(container: &Container) -> Vec<u32> {
    let out = container
        .run(&[
            "sh",
            "-c",
            "for p in /proc/[0-9]*; do case \"$(tr '\\0' ' ' < $p/cmdline 2>/dev/null)\" in \
             */brood-server\\ serve*) echo ${p#/proc/};; esac; done",
        ])
        .await;
    out.lines().filter_map(|l| l.trim().parse().ok()).collect()
}

/// Runs `brood` with `args` and the server directory given, and returns its exit status, standard
/// output, standard error, and the time it took.
fn brood(args: &[&str], server_dir: &str) -> (bool, String, String, Duration) {
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_brood"))
        .args(args)
        .env("BROOD_SERVER_DIR", server_dir)
        .output()
        .expect("run brood");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        started.elapsed(),
    )
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn ping_a_dev_container_prints_version_and_user_in_under_two_seconds() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(DEV_CONTAINER_IMAGE, "devcontainer").await;
    let (ok, stdout, stderr, took) = brood_ping(&container.id, &env_dir("BROOD_SERVER_DIR"));
    assert!(ok, "brood ping failed: {stderr}");
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        stdout.contains(&format!("server:   brood-server {version}")),
        "{stdout}"
    );
    assert!(stdout.contains("user:     vscode"), "{stdout}");
    assert!(took < Duration::from_secs(2), "brood ping took {took:?}");

    // The server of the remote user made its own socket directory, under the one brood-core
    // placed for every user (API-server-relay-and-listen-ports §2).
    let dirs = container
        .run(&[
            "sh",
            "-c",
            "stat -c '%a %U' /run/brood /run/brood/$(id -u vscode)",
        ])
        .await;
    assert_eq!(dirs.trim(), "1777 root\n700 vscode", "{dirs}");

    // The binary lies at the path of its version and digest (SEC-servers-placed-and-pruned §2).
    let target = target_for(std::env::consts::ARCH).expect("a target for this machine");
    let bytes = std::fs::read(
        std::path::Path::new(&env_dir("BROOD_SERVER_DIR"))
            .join(target)
            .join("brood-server"),
    )
    .expect("the server binary of this machine");
    let digest: String = {
        use sha2::Digest;
        sha2::Sha256::digest(&bytes)
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    let placed = format!("/opt/brood/{version}-{digest}/brood-server");
    let found = container
        .run(&["sh", "-c", &format!("test -x {placed} && echo placed")])
        .await;
    assert_eq!(found.trim(), "placed", "no binary at {placed}");
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn ping_a_plain_container_without_nuc() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "plain").await;
    let (ok, stdout, stderr, _) = brood_ping(&container.id, &env_dir("BROOD_SERVER_DIR"));
    assert!(ok, "brood ping failed: {stderr}");
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        stdout.contains(&format!("server:   brood-server {version}")),
        "{stdout}"
    );
    assert!(stdout.contains("user:     root"), "{stdout}");
    assert!(
        stdout.contains("os:       Debian GNU/Linux 12 (bookworm)"),
        "{stdout}"
    );
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn a_server_of_another_protocol_version_is_refused_with_both_versions() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "mismatch").await;
    let (ok, _, stderr, _) = brood_ping(&container.id, &env_dir("BROOD_MISMATCH_SERVER_DIR"));
    assert!(
        !ok,
        "brood ping accepted a server of another protocol version"
    );
    let ours = brood_client::PROTOCOL_VERSION;
    assert!(stderr.contains(&format!("protocol {ours}")), "{stderr}");
    assert!(
        stderr.contains(&format!("protocol {}", ours + 1)),
        "{stderr}"
    );
    // The error names the Sessions and the command that restarts the server
    // (API-server-relay-and-listen-ports §8).
    assert!(stderr.contains("0 Session(s)"), "{stderr}");
    assert!(stderr.contains("brood restart-server"), "{stderr}");
    let old = serving(&container).await;
    assert_eq!(old.len(), 1, "servers: {old:?}");

    // `brood restart-server` names what it ends, ends it, and starts the server of this brood
    // (§9).
    let server_dir = env_dir("BROOD_SERVER_DIR");
    let (ok, stdout, stderr, _) = brood(&["restart-server", &container.id], &server_dir);
    assert!(ok, "brood restart-server failed: {stderr}");
    assert!(
        stdout.contains(&format!("(protocol {}) and its 0 Session(s)", ours + 1)),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!(
            "started brood-server {}",
            env!("CARGO_PKG_VERSION")
        )),
        "{stdout}"
    );
    let (ok, stdout, stderr, _) = brood_ping(&container.id, &server_dir);
    assert!(ok, "brood ping after the restart failed: {stderr}");
    let now = serving(&container).await;
    assert_eq!(now, vec![pid_of(&stdout)]);
    assert_ne!(now, old, "the old server still runs");
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn the_server_outlives_brood_and_two_pings_reach_the_same_process() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "outlives").await;
    let server_dir = env_dir("BROOD_SERVER_DIR");
    let (ok, first, stderr, _) = brood_ping(&container.id, &server_dir);
    assert!(ok, "the first brood ping failed: {stderr}");
    // brood has ended; its server still runs (API-server-relay-and-listen-ports §1).
    let pid = pid_of(&first);
    assert_eq!(serving(&container).await, vec![pid]);
    let (ok, second, stderr, _) = brood_ping(&container.id, &server_dir);
    assert!(ok, "the second brood ping failed: {stderr}");
    assert_eq!(pid_of(&second), pid, "{first}\n{second}");
    assert_eq!(serving(&container).await, vec![pid]);
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn two_clients_at_once_start_one_server() {
    // Two brood on one host place one after the other through their host lock. The lock of the
    // server in the container, which clients of two hosts need, is decided in-process by
    // brood-server's tests/daemon.rs.
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "at-once").await;
    let server_dir = env_dir("BROOD_SERVER_DIR");
    let pings: Vec<_> = (0..2)
        .map(|_| {
            let (id, dir) = (container.id.clone(), server_dir.clone());
            std::thread::spawn(move || brood_ping(&id, &dir))
        })
        .collect();
    let mut pids = Vec::new();
    for ping in pings {
        let (ok, stdout, stderr, _) = ping.join().expect("a ping thread");
        assert!(ok, "a brood ping failed: {stderr}");
        pids.push(pid_of(&stdout));
    }
    assert_eq!(pids[0], pids[1]);
    assert_eq!(serving(&container).await, vec![pids[0]]);
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn one_tunnel_carries_a_thousand_pings_and_the_server_listens_on_its_socket_alone() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "thousand").await;
    let backend = DockerBackend::connect().expect("engine");
    let server_dir = std::path::PathBuf::from(env_dir("BROOD_SERVER_DIR"));
    let tunnel = open_tunnel(
        &backend,
        &container.id,
        &brood_core::Servers::in_dir(&server_dir),
    )
    .await
    .expect("tunnel");
    let mut connection = Connection::connect(tunnel).await.expect("handshake");
    for sequence in 0..1_000 {
        assert_eq!(connection.ping(sequence).await.expect("ping"), sequence);
    }

    // While the server runs, no TCP socket in the container listens, a line in state 0A, and one
    // Unix socket does, a line with the flag __SO_ACCEPTCON, 00010000: the server's own, in a
    // directory of its user's with the mode 0700 (Q-5, API-server-relay-and-listen-ports §2, §3).
    let tables = container
        .run(&[
            "sh",
            "-c",
            "cat /proc/net/tcp /proc/net/tcp6 /proc/net/unix 2>/dev/null",
        ])
        .await;
    let tcp: Vec<&str> = tables
        .lines()
        .filter(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            f.len() > 3 && f[3] == "0A" && f[0].ends_with(':')
        })
        .collect();
    assert!(tcp.is_empty(), "listening TCP sockets: {tcp:?}");
    let unix: Vec<&str> = tables
        .lines()
        .filter(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            f.len() > 3 && f[3] == "00010000"
        })
        .collect();
    assert_eq!(unix.len(), 1, "listening Unix sockets: {unix:?}");
    assert!(
        unix[0].ends_with(" /run/brood/0/server.sock"),
        "{}",
        unix[0]
    );
    let dir = container
        .run(&["stat", "-c", "%u %a", "/run/brood/0"])
        .await;
    assert_eq!(dir.trim(), "0 700");

    // No daemon socket among the container's mounts, and no daemon address in the environment
    // of the running Brood Server, which is all Brood gives it (Q-1).
    let inspect = container
        .docker
        .inspect_container(&container.id, None)
        .await
        .expect("inspect");
    for mount in inspect.mounts.unwrap_or_default() {
        let paths = format!("{:?} {:?}", mount.source, mount.destination);
        assert!(!paths.contains(".sock"), "a socket mount: {paths}");
    }
    let environ = container
        .run(&[
            "sh",
            "-c",
            "for p in /proc/[0-9]*; do case $(readlink $p/exe 2>/dev/null) in \
             */brood-server) echo found; tr '\\0' '\\n' < $p/environ;; esac; done",
        ])
        .await;
    assert!(
        environ.starts_with("found"),
        "no Brood Server process: {environ}"
    );
    assert!(
        environ.contains("PATH="),
        "the environment was not read: {environ}"
    );
    for variable in ["DOCKER_HOST=", "CONTAINER_HOST="] {
        assert!(!environ.contains(variable), "{variable} in: {environ}");
    }
    assert_eq!(
        connection.ping(1_000).await.expect("ping after the check"),
        1_000
    );
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn the_server_answers_the_handshake_in_an_image_built_from_scratch() {
    let _serial = SERIAL.lock().await;
    let docker = docker();
    let server_dir = env_dir("BROOD_SERVER_DIR");
    let target = target_for(std::env::consts::ARCH).expect("a target for this machine");
    let binary = std::path::Path::new(&server_dir)
        .join(target)
        .join("brood-server");
    let bytes = std::fs::read(&binary).expect("the server binary of this machine");
    // The image holds the binary alone, and the directory brood-core places for the sockets.
    let mut archive = tar::Builder::new(Vec::new());
    let mut dir = tar::Header::new_gnu();
    dir.set_entry_type(tar::EntryType::Directory);
    dir.set_size(0);
    dir.set_mode(0o1777);
    dir.set_cksum();
    archive
        .append_data(&mut dir, "run/brood/", std::io::empty())
        .expect("tar");
    let mut header = tar::Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o755);
    header.set_cksum();
    archive
        .append_data(&mut header, "brood-server", &bytes[..])
        .expect("tar");
    let archive = archive.into_inner().expect("tar");

    let tag = format!("{}", std::process::id());
    let options = CreateImageOptionsBuilder::new()
        .from_src("-")
        .repo("brood-test-scratch")
        .tag(&tag)
        .build();
    let mut import = docker.create_image(
        Some(options),
        Some(bollard::body_full(archive.into())),
        None,
    );
    while let Some(step) = import.next().await {
        step.expect("import the scratch image");
    }
    let _image = Image {
        docker: docker.clone(),
        name: format!("brood-test-scratch:{tag}"),
    };

    // The Brood Server in `serve` mode is the container's process, and keeps it running; the
    // tunnel reaches it through a relay, as every tunnel does (Q-5).
    let body = ContainerCreateBody {
        image: Some(format!("brood-test-scratch:{tag}")),
        cmd: Some(vec!["/brood-server".into(), "serve".into()]),
        ..Default::default()
    };
    let container =
        Container::create(docker.clone(), &format!("brood-test-scratch-{tag}"), body).await;
    let backend = DockerBackend::connect().expect("engine");
    let tunnel = open_tunnel(
        &backend,
        &container.id,
        &brood_core::Servers::in_dir(&server_dir),
    )
    .await
    .expect("a tunnel into the scratch container");
    let mut connection = Connection::connect(tunnel)
        .await
        .expect("handshake in scratch");
    assert_eq!(
        connection.hello().os,
        format!("Linux ({})", std::env::consts::ARCH)
    );
    assert_eq!(connection.ping(3).await.expect("ping"), 3);
}

/// Reads the terminal until its output so far contains `needle`, and returns that output.
async fn read_until(terminal: &mut Terminal, needle: &str) -> String {
    let mut seen = String::new();
    let read = async {
        while !seen.contains(needle) {
            match terminal.next().await.expect("terminal output") {
                Some(Event::Output(data)) => seen.push_str(&String::from_utf8_lossy(&data)),
                other => panic!("expected output, got {other:?} after {seen:?}"),
            }
        }
    };
    if tokio::time::timeout(Duration::from_secs(20), read)
        .await
        .is_err()
    {
        panic!("no {needle:?} within 20 s; the terminal showed {seen:?}");
    }
    seen
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn a_shell_runs_on_after_its_tunnel_ends_and_an_attach_finds_it() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(DEV_CONTAINER_IMAGE, "attach").await;
    let backend = DockerBackend::connect().expect("engine");
    let server_dir = std::path::PathBuf::from(env_dir("BROOD_SERVER_DIR"));
    let size = Size { rows: 24, cols: 80 };
    let tunnel = open_tunnel(
        &backend,
        &container.id,
        &brood_core::Servers::in_dir(&server_dir),
    )
    .await
    .expect("tunnel");
    let mut connection = Connection::connect(tunnel).await.expect("handshake");
    let mut terminal = connection.terminal("", size).await.expect("terminal");
    let id = terminal.id();
    terminal.keys().write(b"echo \"pid=[$$]\"\n").await.unwrap();
    let seen = read_until(&mut terminal, "]\r\n").await;
    let pid = seen
        .split("pid=[")
        .filter_map(|rest| rest.split(']').next()?.parse::<u32>().ok())
        .next()
        .unwrap_or_else(|| panic!("no pid in {seen:?}"));
    // A job that prints while no client is attached.
    terminal
        .keys()
        .write(b"(sleep 1; echo whi''le-away) &\n")
        .await
        .unwrap();
    // The keys reach the shell before the detach: dropping the call drops what it has not sent.
    read_until(&mut terminal, "le-away) &").await;
    drop(terminal);
    drop(connection);
    tokio::time::sleep(Duration::from_secs(2)).await;

    // `brood sessions` lists the shell, not attached (G-13).
    let (ok, listed, stderr, _) = brood(&["sessions", &container.id], &env_dir("BROOD_SERVER_DIR"));
    assert!(ok, "brood sessions failed: {stderr}");
    let row = listed
        .lines()
        .find(|l| l.trim_start().starts_with(&format!("{id} ")))
        .unwrap_or_else(|| panic!("no Session {id} in:\n{listed}"));
    assert!(row.contains("terminal") && row.contains("running"), "{row}");
    assert!(row.contains(" no "), "{row}");

    // The same shell, with what it printed meanwhile (G-12, G-13).
    let tunnel = open_tunnel(
        &backend,
        &container.id,
        &brood_core::Servers::in_dir(&server_dir),
    )
    .await
    .expect("tunnel");
    let mut connection = Connection::connect(tunnel).await.expect("handshake");
    let mut terminal = connection.attach(id, size).await.expect("attach");
    read_until(&mut terminal, "while-away").await;
    terminal
        .keys()
        .write(b"echo \"again=[$$]\"\n")
        .await
        .unwrap();
    read_until(&mut terminal, &format!("again=[{pid}]")).await;

    // A restart names the Session and ends it with the server
    // (API-server-relay-and-listen-ports §9).
    drop(terminal);
    let (ok, stdout, stderr, _) = brood(
        &["restart-server", &container.id],
        &env_dir("BROOD_SERVER_DIR"),
    );
    assert!(ok, "brood restart-server failed: {stderr}");
    assert!(
        stdout.contains(&format!("ending Session {id} (terminal)")),
        "{stdout}"
    );
    // A shell that ended stays a zombie under a PID 1 that reaps nothing, such as `sleep`. It may
    // still be handling its SIGHUP for a moment.
    let check = format!("grep -q '^State:.*[^Z] ' /proc/{pid}/status 2>/dev/null && echo alive");
    let mut alive = String::new();
    for _ in 0..50 {
        alive = container.run(&["sh", "-c", &check]).await;
        if alive.trim().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(alive.trim(), "", "the shell {pid} outlived the restart");
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn the_terminal_service_runs_the_users_shell_and_follows_a_resize() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(DEV_CONTAINER_IMAGE, "terminal").await;
    let backend = DockerBackend::connect().expect("engine");
    let server_dir = std::path::PathBuf::from(env_dir("BROOD_SERVER_DIR"));
    let tunnel = open_tunnel(
        &backend,
        &container.id,
        &brood_core::Servers::in_dir(&server_dir),
    )
    .await
    .expect("tunnel");
    let mut connection = Connection::connect(tunnel).await.expect("handshake");
    let mut terminal = connection
        .terminal("xterm-brood", Size { rows: 24, cols: 80 })
        .await
        .expect("terminal");
    let keys = terminal.keys();
    // The quotes keep the echo of the typed line from matching the expanded output.
    keys.write(b"echo \"term=$TERM\" \"user=$(id -un)\"\n")
        .await
        .unwrap();
    read_until(&mut terminal, "term=xterm-brood user=vscode").await;
    keys.resize(Size {
        rows: 33,
        cols: 111,
    })
    .await
    .unwrap();
    keys.write(b"stty size\n").await.unwrap();
    read_until(&mut terminal, "33 111").await;
    keys.write(b"exit 4\n").await.unwrap();
    loop {
        match terminal.next().await.expect("terminal output") {
            Some(Event::Output(_)) => continue,
            Some(Event::Exit(status)) => {
                assert_eq!(status.as_shell_status(), 4);
                break;
            }
            Some(Event::TakenOver) => panic!("another client took the terminal over"),
            None => panic!("the terminal ended without an exit"),
        }
    }
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn brood_shell_shows_the_output_and_ends_with_the_shells_exit_status() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(DEV_CONTAINER_IMAGE, "shell").await;
    let mut child = Command::new(env!("CARGO_BIN_EXE_brood"))
        .args(["shell", &container.id])
        .env("BROOD_SERVER_DIR", env_dir("BROOD_SERVER_DIR"))
        .env("TERM", "xterm-brood")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run brood shell");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"echo \"term=$TERM\" \"user=$(id -un)\"; exit 5\n")
        .unwrap();
    let output = child.wait_with_output().expect("brood shell ends");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stdout.contains("term=xterm-brood user=vscode"),
        "stdout: {stdout}\nstderr: {stderr}"
    );
    assert_eq!(output.status.code(), Some(5), "stderr: {stderr}");
}

/// `brood shell` on a local pseudo-terminal, as a user's terminal window runs it: the test holds
/// the controlling side, reads what `brood` shows, types, and resizes.
struct LocalTerminal {
    master: std::fs::File,
    shown: std::sync::Arc<std::sync::Mutex<String>>,
}

impl LocalTerminal {
    /// Starts `brood shell <container>` as the session leader of a new pseudo-terminal.
    fn run_brood_shell(container: &str) -> (Self, std::process::Child) {
        use rustix::fs::{Mode, OFlags};
        use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
        use std::os::unix::ffi::OsStringExt;
        use std::os::unix::process::CommandExt;

        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)
            .expect("a pseudo-terminal");
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();
        rustix::termios::tcsetwinsize(&master, winsize(24, 80)).unwrap();
        let name = std::ffi::OsString::from_vec(ptsname(&master, Vec::new()).unwrap().into_bytes());
        let subordinate = rustix::fs::open(
            std::path::PathBuf::from(name),
            OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_brood"));
        command
            .args(["shell", container])
            .env("BROOD_SERVER_DIR", env_dir("BROOD_SERVER_DIR"))
            .env("TERM", "xterm-brood")
            .stdin(Stdio::from(subordinate.try_clone().unwrap()))
            .stdout(Stdio::from(subordinate.try_clone().unwrap()))
            .stderr(Stdio::from(subordinate));
        // SAFETY: setsid and ioctl are async-signal-safe and allocate nothing.
        unsafe {
            command.pre_exec(|| {
                rustix::process::setsid()?;
                let stdin = std::os::fd::BorrowedFd::borrow_raw(0);
                rustix::process::ioctl_tiocsctty(stdin)?;
                Ok(())
            });
        }
        let child = command.spawn().expect("run brood shell");

        let master = std::fs::File::from(master);
        let shown = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let (mut reader, seen) = (master.try_clone().unwrap(), shown.clone());
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while let Ok(n) = std::io::Read::read(&mut reader, &mut buffer) {
                if n == 0 {
                    break;
                }
                seen.lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&buffer[..n]));
            }
        });
        (Self { master, shown }, child)
    }

    fn type_line(&mut self, line: &str) {
        self.master.write_all(line.as_bytes()).unwrap();
    }

    /// Types `line` every half second until the terminal shows `needle`.
    fn type_until(&mut self, line: &str, needle: &str) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            self.type_line(line);
            std::thread::sleep(Duration::from_millis(500));
            let shown = self.shown.lock().unwrap().clone();
            if shown.contains(needle) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "no {needle:?} within 20 s; the terminal showed {shown:?}"
            );
        }
    }

    fn resize(&self, rows: u16, cols: u16) {
        rustix::termios::tcsetwinsize(&self.master, winsize(rows, cols)).unwrap();
    }
}

fn winsize(rows: u16, cols: u16) -> rustix::termios::Winsize {
    rustix::termios::Winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn brood_shell_follows_a_resize_of_the_local_terminal() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(DEV_CONTAINER_IMAGE, "resize").await;
    let id = container.id.clone();
    let (status, shown) = tokio::task::spawn_blocking(move || {
        let (mut local, mut child) = LocalTerminal::run_brood_shell(&id);
        local.type_until("stty size\n", "24 80");
        // The kernel sends SIGWINCH to brood, which tells the Brood Server.
        local.resize(40, 120);
        local.type_until("stty size\n", "40 120");
        local.type_line("exit 6\n");
        let status = child.wait().expect("brood shell ends");
        let shown = local.shown.lock().unwrap().clone();
        (status, shown)
    })
    .await
    .unwrap();
    assert_eq!(status.code(), Some(6), "the terminal showed {shown:?}");
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn files_and_processes_work_in_a_container_and_stay_inside_it() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "files").await;
    let backend = DockerBackend::connect().expect("engine");
    let server_dir = std::path::PathBuf::from(env_dir("BROOD_SERVER_DIR"));
    let tunnel = open_tunnel(
        &backend,
        &container.id,
        &brood_core::Servers::in_dir(&server_dir),
    )
    .await
    .expect("tunnel");
    let mut connection = Connection::connect(tunnel).await.expect("handshake");

    // A file written and read back, and listed in its directory; the container sees it too.
    connection
        .write_file("/tmp/brood/note.txt", b"from the client\n", 0, true)
        .await
        .expect("write");
    assert_eq!(
        connection
            .read_file("/tmp/brood/note.txt")
            .await
            .expect("read"),
        b"from the client\n"
    );
    let entries = connection.list_dir("/tmp/brood").await.expect("list");
    assert_eq!(entries.len(), 1);
    assert_eq!(
        (entries[0].name.as_str(), entries[0].kind, entries[0].mode),
        ("note.txt", EntryKind::File, 0o644)
    );
    assert_eq!(
        container.run(&["cat", "/tmp/brood/note.txt"]).await,
        "from the client\n"
    );

    // A path that climbs above the root is refused, not read on the host.
    match connection.read_file("/../../etc/hostname").await {
        Err(error @ ClientError::Call(_)) => {
            assert!(error.to_string().contains("holds '..'"), "{error}")
        }
        other => panic!("read above the root: {other:?}"),
    }

    // A command's two streams and its exit status.
    let argv: Vec<String> = ["sh", "-c", "echo out; echo err >&2; exit 3"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut process = connection.run(&argv, &[], "").await.expect("run");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = loop {
        match process.next().await.expect("output") {
            Some(ProcessEvent::Stdout(d)) => out.extend(d),
            Some(ProcessEvent::Stderr(d)) => err.extend(d),
            Some(ProcessEvent::Exit(status)) => break status,
            Some(ProcessEvent::TakenOver) => panic!("taken over"),
            None => panic!("no exit"),
        }
    };
    assert_eq!(
        (out.as_slice(), err.as_slice()),
        (&b"out\n"[..], &b"err\n"[..])
    );
    assert_eq!(status, ExitStatus { code: 3, signal: 0 });

    // A stopped command ends, and its status comes back.
    let argv: Vec<String> = ["sleep", "300"].iter().map(|s| s.to_string()).collect();
    let mut process = connection.run(&argv, &[], "").await.expect("run sleep");
    process.control().signal(15).await.expect("signal");
    let status = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Some(ProcessEvent::Exit(status)) = process.next().await.expect("output") {
                return status;
            }
        }
    })
    .await
    .expect("the stopped command ended within 10 s");
    assert_eq!(
        status,
        ExitStatus {
            code: 0,
            signal: 15
        }
    );
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn brood_exec_passes_the_streams_and_ends_with_the_commands_status() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "exec").await;
    let mut child = Command::new(env!("CARGO_BIN_EXE_brood"))
        .args([
            "exec",
            &container.id,
            "--",
            "sh",
            "-c",
            "read l; echo \"got $l\"; echo err >&2; exit 4",
        ])
        .env("BROOD_SERVER_DIR", env_dir("BROOD_SERVER_DIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run brood exec");
    child.stdin.take().unwrap().write_all(b"typed\n").unwrap();
    let output = child.wait_with_output().expect("brood exec ends");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stdout, "got typed\n", "stderr: {stderr}");
    assert!(stderr.ends_with("err\n"), "stderr: {stderr}");
    assert_eq!(output.status.code(), Some(4), "stderr: {stderr}");
}

/// Starts `brood exec <container> -- sh -c <script>` with its streams piped.
fn brood_exec(container: &str, script: &str) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_brood"))
        .args(["exec", container, "--", "sh", "-c", script])
        .env("BROOD_SERVER_DIR", env_dir("BROOD_SERVER_DIR"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run brood exec")
}

/// Sends `signal` to the process `pid` on this host.
fn signal(pid: u32, signal: &str) {
    let sent = Command::new("kill")
        .args([signal, &pid.to_string()])
        .status()
        .expect("kill");
    assert!(sent.success(), "kill {signal} {pid}");
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn brood_exec_detaches_on_sigterm_and_brood_attach_collects_the_output_and_exit() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "exec-detach").await;
    let child = brood_exec(&container.id, "echo early; sleep 3; echo late; exit 4");
    // The Session runs once `early` came; the detach follows SIGTERM (G-12).
    tokio::time::sleep(Duration::from_secs(2)).await;
    signal(child.id(), "-TERM");
    let output = child.wait_with_output().expect("brood exec ends");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stdout, "early\n", "stderr: {stderr}");
    // A detach by a signal ends brood with 128 and its number, never 0 (§8).
    assert_eq!(output.status.code(), Some(143), "stderr: {stderr}");
    let id: String = stderr
        .split("detached from Session ")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .unwrap_or_else(|| panic!("no Session id in: {stderr}"))
        .to_string();

    // Once the command ended, an attach prints all it kept and ends with its status (G-13).
    tokio::time::sleep(Duration::from_secs(3)).await;
    let (_, listed, _, _) = brood(&["sessions", &container.id], &env_dir("BROOD_SERVER_DIR"));
    assert!(listed.contains("exited 4"), "{listed}");
    let (ok, stdout, stderr, _) = brood(
        &["attach", &id, &container.id],
        &env_dir("BROOD_SERVER_DIR"),
    );
    assert!(!ok, "brood attach ended with 0: {stderr}");
    assert_eq!(stdout, "early\nlate\n", "stderr: {stderr}");
    let (_, listed, _, _) = brood(&["sessions", &container.id], &env_dir("BROOD_SERVER_DIR"));
    assert!(!listed.contains("exited 4"), "the Session stays: {listed}");
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn ctrl_c_on_brood_exec_reaches_the_command() {
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "exec-int").await;
    let child = brood_exec(
        &container.id,
        "trap 'echo interrupted; exit 9' INT; echo ready; while :; do sleep 0.1; done",
    );
    tokio::time::sleep(Duration::from_secs(2)).await;
    signal(child.id(), "-INT");
    let output = child.wait_with_output().expect("brood exec ends");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stdout, "ready\ninterrupted\n", "stderr: {stderr}");
    assert_eq!(output.status.code(), Some(9), "stderr: {stderr}");
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn a_reader_that_goes_away_ends_the_command_of_brood_exec() {
    use std::io::BufRead;
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "exec-pipe").await;
    // `brood exec -- yes | head -1`: the reader goes after one line.
    let mut child = brood_exec(&container.id, "yes");
    let mut line = String::new();
    std::io::BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "y\n");
    let status = child.wait().expect("brood exec ends");
    assert_eq!(status.code(), Some(141), "brood exec ended with {status}");
    // The command got SIGPIPE and its Session went with it.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let (_, listed, _, _) = brood(&["sessions", &container.id], &env_dir("BROOD_SERVER_DIR"));
    assert!(!listed.contains("running"), "{listed}");
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn brood_kill_ends_a_detached_session_by_its_id_while_a_client_watches_it() {
    //! Verifies: API-sessions-resume-where-stopped G-15 G-16
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "kill").await;
    let child = brood_exec(
        &container.id,
        "trap 'exit 7' TERM; echo ready; while :; do sleep 0.1; done",
    );
    tokio::time::sleep(Duration::from_secs(2)).await;
    signal(child.id(), "-HUP");
    let output = child.wait_with_output().expect("brood exec ends");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let id: String = stderr
        .split("detached from Session ")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .unwrap_or_else(|| panic!("no Session id in: {stderr}"))
        .to_string();
    let server_dir = env_dir("BROOD_SERVER_DIR");
    // A watcher sees what the Session kept, and is counted.
    let watcher = Command::new(env!("CARGO_BIN_EXE_brood"))
        .args(["attach", "--watch", &id, &container.id])
        .env("BROOD_SERVER_DIR", &server_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run brood attach --watch");
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (_, listed, _, _) = brood(&["sessions", &container.id], &server_dir);
    let row = listed
        .lines()
        .find(|line| line.split_whitespace().next() == Some(id.as_str()))
        .unwrap_or_else(|| panic!("no row of Session {id}: {listed}"));
    // ID KIND STATE ATTACHED WATCHERS: a running Session's state is one word.
    assert_eq!(
        row.split_whitespace().nth(4),
        Some("1"),
        "one watcher: {listed}"
    );

    let (ok, stdout, stderr, _) = brood(&["kill", &id, &container.id], &server_dir);
    assert!(ok, "brood kill failed: {stderr}");
    assert!(stdout.contains(&format!("Session {id}")), "{stdout}");
    // The watcher receives the exit and ends with its status; its receipt removes the Session.
    let output = watcher
        .wait_with_output()
        .expect("brood attach --watch ends");
    let watched = String::from_utf8_lossy(&output.stdout);
    assert!(watched.contains("ready"), "{watched}");
    assert_eq!(
        output.status.code(),
        Some(7),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (_, listed, _, _) = brood(&["sessions", &container.id], &server_dir);
    assert!(!listed.contains("exited 7"), "{listed}");
}

#[tokio::test]
#[ignore = "needs a container engine"]
async fn a_started_server_prunes_an_old_folder_past_its_grace_and_keeps_its_own() {
    //! Verifies: G-20 SEC-servers-placed-and-pruned
    let _serial = SERIAL.lock().await;
    let container = Container::sleeping(PLAIN_IMAGE, "prune").await;
    let server_dir = env_dir("BROOD_SERVER_DIR");
    let (ok, _, stderr, _) = brood(&["ping", &container.id], &server_dir);
    assert!(ok, "brood ping failed: {stderr}");
    let own = container.run(&["sh", "-c", "ls -d /opt/brood/*/"]).await;
    let own = own.trim().to_string();
    assert!(
        own.ends_with('/') && !own.contains('\n'),
        "one placed folder: {own:?}"
    );

    // An old folder of another build, which no process runs from.
    let old = "/opt/brood/0.0.0-0000000000000000";
    container
        .run(&[
            "sh",
            "-c",
            &format!("mkdir -p {old} && touch {old}/brood-server"),
        ])
        .await;
    let exists = async |path: &str| {
        container
            .run(&["sh", "-c", &format!("test -e {path} && echo yes")])
            .await
            .trim()
            == "yes"
    };

    // A server that starts prunes; the old folder arrived within the grace, and stays.
    let (ok, _, stderr, _) = brood(&["restart-server", &container.id], &server_dir);
    assert!(ok, "brood restart-server failed: {stderr}");
    let (ok, _, stderr, _) = brood(&["ping", &container.id], &server_dir);
    assert!(ok, "brood ping failed: {stderr}");
    assert!(exists(old).await, "a folder within the grace was removed");

    // Past the grace, here none, the prune as root removes it and keeps the running server's.
    let pruned = container
        .run(&[
            "sh",
            "-c",
            &format!("{own}brood-server prune --grace 0 2>&1"),
        ])
        .await;
    assert!(pruned.contains(old), "the prune named nothing: {pruned}");
    assert!(!exists(old).await, "the old folder stayed: {pruned}");
    assert!(
        exists(&format!("{own}brood-server")).await,
        "its own folder went"
    );
}
