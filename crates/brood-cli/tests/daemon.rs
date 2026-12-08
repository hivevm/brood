//! `brood daemon` on its own: one per user, told of by `status`, ended by `stop`. Its engine is a
//! socket that never answers, so it holds no forward; the forwards it holds are tested against a real engine in
//! `crates/brood-cli/tests/workspaces.rs`.
//! Verifies: API-daemon-holds-ports-both-ways G-19

use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// A private runtime directory for this test's daemon, and an engine that never answers, the
/// socket `engine.sock` the test listens on in it.
fn brood(runtime: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_brood"));
    command.env("XDG_RUNTIME_DIR", runtime).env(
        "DOCKER_HOST",
        format!("unix://{}", runtime.join("engine.sock").display()),
    );
    command
}

fn run(runtime: &std::path::Path, args: &[&str]) -> (bool, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = brood(runtime).args(args).output().expect("run brood");
    (
        status.success(),
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

#[test]
fn one_daemon_runs_tells_of_itself_and_stops() {
    let runtime = std::env::temp_dir().join(format!("brood-daemon-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&runtime);
    std::fs::create_dir_all(&runtime).unwrap();
    let _engine = std::os::unix::net::UnixListener::bind(runtime.join("engine.sock")).unwrap();

    let (ok, _, stderr) = run(&runtime, &["daemon", "status"]);
    assert!(!ok && stderr.contains("no brood daemon runs"), "{stderr}");

    let mut daemon = brood(&runtime)
        .arg("daemon")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start brood daemon");
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        let (ok, stdout, _) = run(&runtime, &["daemon", "status"]);
        if ok {
            break stdout;
        }
        assert!(Instant::now() < deadline, "the daemon never answered");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.contains(&format!("pid {}", daemon.id())), "{status}");
    assert!(status.contains("brood/daemon.sock"), "{status}");

    // A second start ends at once, and names the first.
    let (ok, _, stderr) = run(&runtime, &["daemon"]);
    assert!(!ok, "a second daemon ran");
    assert!(
        stderr.contains(&format!("another brood daemon runs (pid {})", daemon.id())),
        "{stderr}"
    );

    let (ok, stdout, stderr) = run(&runtime, &["daemon", "stop"]);
    assert!(ok, "{stderr}");
    assert!(
        stdout.contains(&format!("stopped brood daemon (pid {})", daemon.id())),
        "{stdout}"
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    let ended = loop {
        if let Some(status) = daemon.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "the daemon kept running after stop"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(ended.success(), "{ended}");
    let (ok, _, stderr) = run(&runtime, &["daemon", "status"]);
    assert!(!ok && stderr.contains("no brood daemon runs"), "{stderr}");
    let _ = std::fs::remove_dir_all(&runtime);
}
