//! `brood daemon` on its own: one per user, told of by `status`, ended by `stop`. Its engine is a
//! socket that never answers, so it holds no forward; the forwards it holds are tested against a real engine in
//! `crates/brood-cli/tests/workspaces.rs`.
//! Verifies: API-daemon-holds-ports-both-ways G-19

use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// A private runtime directory for this test's daemon, which holds the state too, and an engine that
/// never answers, the socket `engine.sock` the test listens on in it.
fn brood(runtime: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_brood"));
    command
        .env("XDG_RUNTIME_DIR", runtime)
        .env("XDG_STATE_HOME", runtime.join("state"))
        .env(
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

#[test]
fn serve_names_the_daemon_that_runs_on_after_ctrl_c() {
    use std::io::{BufRead, BufReader, Read};
    let runtime = std::env::temp_dir().join(format!("brood-serve-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&runtime);
    std::fs::create_dir_all(&runtime).unwrap();
    let _engine = std::os::unix::net::UnixListener::bind(runtime.join("engine.sock")).unwrap();

    let mut serve = brood(&runtime)
        .arg("serve")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start brood serve");
    let mut output = BufReader::new(serve.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("holds the forwards") {
        line.clear();
        assert!(output.read_line(&mut line).unwrap() > 0, "serve ended");
    }
    // It catches Ctrl-C from before that line on.
    let sent = Command::new("kill")
        .args(["-INT", &serve.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    let mut rest = String::new();
    output.read_to_string(&mut rest).unwrap();
    let ended = serve.wait().unwrap();
    let (ok, status, _) = run(&runtime, &["daemon", "status"]);
    let (stopped, _, _) = run(&runtime, &["daemon", "stop"]);
    let _ = std::fs::remove_dir_all(&runtime);

    assert!(ended.success(), "{ended}: {rest}");
    assert!(ok && stopped, "the daemon did not run on after serve");
    assert!(rest.contains("these run on without it"), "{rest}");
    assert!(rest.contains("`brood daemon stop`"), "{rest}");
    let pid = rest
        .split("(pid ")
        .nth(1)
        .and_then(|r| r.split(')').next())
        .expect("the daemon's process id");
    assert!(status.contains(&format!("pid {pid}")), "{status}");
}
