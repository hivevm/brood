//! Terminal Sessions in one process, after the test pattern of `handshake.rs`: several
//! connections to one Brood Server's service, each joined by an in-memory duplex stream, and a
//! real pseudo-terminal and shell of the user who runs the test.
//! Verifies: API-sessions-resume-where-stopped G-18 G-19

use std::sync::Arc;
use std::time::Duration;

use brood_client::{Connection, Event, ExitStatus, Process, ProcessEvent, Size, Terminal};
use brood_server::{BroodService, Identity, serve_shared};

const SIZE: Size = Size { rows: 24, cols: 80 };
const BIG: Size = Size {
    rows: 33,
    cols: 111,
};

/// One server's service, which every connection of a test shares.
fn server() -> Arc<BroodService> {
    Arc::new(BroodService::new(
        brood_proto::PROTOCOL_VERSION,
        Identity::of_this_process(),
    ))
}

/// A new connection to `server`, as a new tunnel gives one.
async fn connect(server: &Arc<BroodService>) -> Connection {
    let (client_end, server_end) = tokio::io::duplex(1024 * 1024);
    tokio::spawn(serve_shared(server_end, Arc::clone(server)));
    Connection::connect(client_end).await.expect("handshake")
}

/// A shell that runs `script` in place of an interactive shell.
async fn running(connection: &mut Connection, script: &str) -> Terminal {
    let command = ["sh".to_string(), "-c".to_string(), script.to_string()];
    connection
        .terminal_running("", SIZE, &command, "")
        .await
        .expect("terminal")
}

/// Reads output until it contains `needle`, and returns it.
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
    if tokio::time::timeout(Duration::from_secs(10), read)
        .await
        .is_err()
    {
        panic!("no {needle:?} within 10 s; the terminal showed {seen:?}");
    }
    seen
}

/// A scratch file of this test.
fn scratch(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("brood-sessions-{name}-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_connection_sends_no_signal_and_the_shell_runs_on() {
    let server = server();
    let mut first = connect(&server).await;
    let caught = scratch("hup");
    let script = format!(
        "trap 'echo HUP > {}; exit' HUP; echo \"ready=[$$]\"; while :; do sleep 0.1; done",
        caught.display()
    );
    let mut terminal = running(&mut first, &script).await;
    let id = terminal.id();
    let seen = read_until(&mut terminal, "]").await;
    let pid: i32 = seen
        .split("ready=[")
        .filter_map(|rest| rest.split(']').next()?.parse().ok())
        .next()
        .unwrap_or_else(|| panic!("no pid in {seen:?}"));
    drop(terminal);
    drop(first);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!caught.exists(), "the shell caught SIGHUP");

    let mut second = connect(&server).await;
    assert_eq!(second.hello().sessions, 1);
    let listed = second.sessions().await.expect("sessions");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, id);
    assert_eq!(listed[0].kind, "terminal");
    assert_eq!(listed[0].command[0], "sh");
    assert!(!listed[0].attached);
    assert_eq!(listed[0].exit, None);
    let again = second.attach(id, SIZE).await.expect("attach");
    assert!(!caught.exists(), "the shell caught SIGHUP");
    drop(again);
    let _ = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status();
    let _ = std::fs::remove_file(&caught);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_attach_receives_the_output_kept_while_no_client_was_attached_then_the_new() {
    let server = server();
    let mut connection = connect(&server).await;
    let mut terminal = connection.terminal("", SIZE).await.expect("terminal");
    let id = terminal.id();
    terminal
        .keys()
        .write(b"(sleep 0.5; echo mark''er) &\n")
        .await
        .unwrap();
    read_until(&mut terminal, "$").await;
    drop(terminal);
    tokio::time::sleep(Duration::from_secs(1)).await;

    let mut connection = connect(&server).await;
    let mut terminal = connection.attach(id, SIZE).await.expect("attach");
    match terminal.next().await.expect("output") {
        Some(Event::Output(kept)) => {
            let kept = String::from_utf8_lossy(&kept);
            assert!(kept.contains("marker"), "{kept}");
        }
        other => panic!("expected the kept output, got {other:?}"),
    }
    terminal.keys().write(b"echo ne''w\n").await.unwrap();
    read_until(&mut terminal, "new").await;
    terminal.keys().write(b"exit\n").await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_attach_receives_the_last_mebibyte_of_a_larger_output() {
    let server = server();
    let mut connection = connect(&server).await;
    let script = "sleep 0.3; head -c 1200000 /dev/zero | tr '\\0' x; echo; echo END; \
                  while :; do sleep 0.1; done";
    let terminal = running(&mut connection, script).await;
    let id = terminal.id();
    drop(terminal);

    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        let mut connection = connect(&server).await;
        let mut terminal = connection.attach(id, SIZE).await.expect("attach");
        if let Some(Event::Output(kept)) = terminal.next().await.expect("output")
            && kept.ends_with(b"END\r\n")
        {
            assert_eq!(kept.len(), brood_server::sessions::KEPT);
            assert!(kept.starts_with(b"xxxx"));
            terminal.keys().write(b"\x03").await.unwrap();
            return;
        }
        assert!(std::time::Instant::now() < deadline, "no END within 10 s");
        drop(terminal);
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_attach_sets_its_size_and_the_program_redraws_on_sigwinch() {
    let server = server();
    let mut connection = connect(&server).await;
    let mut terminal = running(
        &mut connection,
        "trap 'echo redraw; stty size' WINCH; echo ready; while :; do sleep 0.1; done",
    )
    .await;
    let id = terminal.id();
    read_until(&mut terminal, "ready").await;
    drop(terminal);

    let mut connection = connect(&server).await;
    let mut terminal = connection
        .attach(
            id,
            Size {
                rows: 33,
                cols: 111,
            },
        )
        .await
        .expect("attach");
    read_until(&mut terminal, "33 111").await;
    // Every redraw of this attach lands in the kept output before the next attach.
    tokio::time::sleep(Duration::from_millis(400)).await;
    drop(terminal);

    // The same size again: the kernel signals no change, so the redraw is the server's own.
    let mut connection = connect(&server).await;
    let mut terminal = connection.attach(id, BIG).await.expect("attach");
    // The kept output comes first, in one piece, and holds the earlier redraws.
    match terminal.next().await.expect("output") {
        Some(Event::Output(kept)) => assert!(String::from_utf8_lossy(&kept).contains("33 111")),
        other => panic!("expected the kept output, got {other:?}"),
    }
    read_until(&mut terminal, "redraw").await;
    terminal.keys().write(b"\x03").await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_client_takes_the_session_over_and_the_first_is_told() {
    let server = server();
    let mut a = connect(&server).await;
    let mut first = a.terminal("", SIZE).await.expect("terminal");
    let id = first.id();
    let mut b = connect(&server).await;
    let mut second = b.attach(id, SIZE).await.expect("attach");

    let told = async {
        loop {
            match first.next().await.expect("output") {
                Some(Event::Output(_)) => continue,
                other => return other,
            }
        }
    };
    let told = tokio::time::timeout(Duration::from_secs(10), told)
        .await
        .expect("a notice within 10 s");
    assert_eq!(told, Some(Event::TakenOver));
    assert!(b.sessions().await.unwrap()[0].attached);

    second.keys().write(b"echo ta''ken\n").await.unwrap();
    read_until(&mut second, "taken").await;
    second.keys().write(b"exit\n").await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reattach_takes_back_only_an_attach_of_its_own_identity() {
    //! Verifies: API-sessions-resume-where-stopped G-21
    let server = server();
    let mut a = connect(&server).await;
    a.set_identity("run-a");
    let first = a.terminal("", SIZE).await.expect("terminal");
    let id = first.id();

    // Another client writes: a reattach of `run-b`, terminal or process alike, is refused, and
    // the writer keeps the Session.
    let mut b = connect(&server).await;
    b.set_identity("run-b");
    let Err(refused) = b.reattach(id, SIZE, false, 0).await else {
        panic!("a reattach of another identity took the Session");
    };
    assert!(refused.is_taken(), "{refused}");
    let listed = b.sessions().await.unwrap();
    assert_eq!(listed[0].writer, "run-a");
    // A watcher of another identity reclaims nothing, and is not refused.
    let watching = b.reattach(id, SIZE, true, 0).await.expect("watch");
    drop(watching);

    // The same identity over a new connection takes its own old attach back.
    let mut again = connect(&server).await;
    again.set_identity("run-a");
    let mut second = again.reattach(id, SIZE, false, 0).await.expect("reattach");
    assert_eq!(again.sessions().await.unwrap()[0].writer, "run-a");
    second.keys().write(b"echo ba''ck\n").await.unwrap();
    read_until(&mut second, "back").await;
    second.keys().write(b"exit\n").await.unwrap();
    drop(first);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_process_reattach_of_another_identity_is_refused() {
    //! Verifies: API-sessions-resume-where-stopped G-21
    let server = server();
    let mut a = connect(&server).await;
    a.set_identity("run-a");
    let first = process(&mut a, "sleep 30").await;
    let id = first.id().expect("a Session");
    let mut b = connect(&server).await;
    b.set_identity("run-b");
    let Err(refused) = b.reattach_process(id, false, 0).await else {
        panic!("a reattach of another identity took the Session");
    };
    assert!(refused.is_taken(), "{refused}");
    // A plain attach still takes it over, as `brood attach` does.
    let _taken = b.attach_process(id).await.expect("attach");
    assert_eq!(b.sessions().await.unwrap()[0].writer, "run-b");
    b.kill(id, 9).await.ok();
    drop(first);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exit_while_no_client_is_attached_reaches_the_next_attach_once() {
    let server = server();
    let mut connection = connect(&server).await;
    let terminal = running(&mut connection, "echo bye; sleep 0.3; exit 5").await;
    let id = terminal.id();
    drop(terminal);

    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while connection.sessions().await.unwrap()[0].exit.is_none() {
        assert!(std::time::Instant::now() < deadline, "no exit within 10 s");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let listed = connection.sessions().await.unwrap();
    assert_eq!(listed[0].exit.map(|e| e.as_shell_status()), Some(5));

    let mut terminal = connection.attach(id, SIZE).await.expect("attach");
    let mut kept = String::new();
    let status = loop {
        match terminal.next().await.expect("output") {
            Some(Event::Output(data)) => kept.push_str(&String::from_utf8_lossy(&data)),
            Some(Event::Exit(status)) => break status,
            other => panic!("expected the exit, got {other:?}"),
        }
    };
    assert!(kept.contains("bye"), "{kept}");
    assert_eq!(status.as_shell_status(), 5);
    // The receipt of the exit lets the Session go (§6).
    gone(&mut connection, id).await;
    assert!(
        connection.attach(id, SIZE).await.is_err(),
        "attached to a gone Session"
    );
}

/// Waits up to five seconds until the Session `id` is gone from the list.
async fn gone(connection: &mut Connection, id: u64) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while connection
        .sessions()
        .await
        .unwrap()
        .iter()
        .any(|info| info.id == id)
    {
        assert!(
            std::time::Instant::now() < deadline,
            "the Session {id} stays"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// A process Session of `script`, through `sh`.
async fn process(connection: &mut Connection, script: &str) -> Process {
    let argv = ["sh".to_string(), "-c".to_string(), script.to_string()];
    connection
        .run_session(&argv, &[], "", false)
        .await
        .expect("process")
}

/// Reads a process until it ends, and returns its standard output, error, and exit.
async fn collect(process: &mut Process) -> (String, String, ExitStatus) {
    let read = async {
        let (mut out, mut err) = (String::new(), String::new());
        loop {
            match process.next().await.expect("process output") {
                Some(ProcessEvent::Stdout(d)) => out.push_str(&String::from_utf8_lossy(&d)),
                Some(ProcessEvent::Stderr(d)) => err.push_str(&String::from_utf8_lossy(&d)),
                Some(ProcessEvent::Exit(status)) => return (out, err, status),
                other => panic!("expected output, got {other:?} after {out:?}"),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), read)
        .await
        .expect("the process ended within 10 s")
}

#[tokio::test(flavor = "multi_thread")]
async fn an_attached_process_session_passes_its_streams_and_its_exit() {
    let server = server();
    let mut connection = connect(&server).await;
    let mut ran = process(&mut connection, "echo out; echo err >&2; exit 3").await;
    let id = ran.id().expect("a Session");
    let (out, err, status) = collect(&mut ran).await;
    assert_eq!((out.as_str(), err.as_str()), ("out\n", "err\n"));
    assert_eq!(status.as_shell_status(), 3);
    gone(&mut connection, id).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_detached_process_runs_on_and_an_attach_collects_its_output_and_exit() {
    let server = server();
    let mut connection = connect(&server).await;
    let ran = process(
        &mut connection,
        "sleep 0.5; echo late; echo oops >&2; exit 4",
    )
    .await;
    let id = ran.id().expect("a Session");
    ran.detach().await;
    let listed = connection.sessions().await.unwrap();
    assert_eq!(listed[0].kind, "process");
    assert!(!listed[0].attached);
    tokio::time::sleep(Duration::from_secs(1)).await;

    let mut again = connect(&server).await;
    let mut ran = again.attach_process(id).await.expect("attach");
    let (out, err, status) = collect(&mut ran).await;
    assert_eq!((out.as_str(), err.as_str()), ("late\n", "oops\n"));
    assert_eq!(status.as_shell_status(), 4);
    gone(&mut again, id).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signal_reaches_the_process_group_and_input_reaches_the_command() {
    let server = server();
    let mut connection = connect(&server).await;
    let mut ran = process(
        &mut connection,
        "trap 'echo got-int; exit 9' INT; read line; echo \"read=$line\"; \
         while :; do sleep 0.1; done",
    )
    .await;
    let id = ran.id().expect("a Session");
    ran.control().write(b"typed\n").await.unwrap();
    let mut seen = String::new();
    while !seen.contains("read=typed") {
        match ran.next().await.expect("output") {
            Some(ProcessEvent::Stdout(d)) => seen.push_str(&String::from_utf8_lossy(&d)),
            other => panic!("expected output, got {other:?}"),
        }
    }
    ran.control().signal(2).await.unwrap();
    let (out, _, status) = collect(&mut ran).await;
    assert!(out.contains("got-int"), "{out}");
    assert_eq!(status.as_shell_status(), 9);
    gone(&mut connection, id).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn keys_typed_before_a_detach_reach_the_shell() {
    let server = server();
    let mut connection = connect(&server).await;
    let mut terminal = connection.terminal("", SIZE).await.expect("terminal");
    let id = terminal.id();
    read_until(&mut terminal, "$").await;
    // Typed and detached at once: the detach waits for the keys (§8).
    terminal
        .keys()
        .write(b"echo ty''ped-before\n")
        .await
        .unwrap();
    terminal.detach().await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    let mut again = connect(&server).await;
    let mut terminal = again.attach(id, SIZE).await.expect("attach");
    read_until(&mut terminal, "typed-before").await;
    terminal.keys().write(b"exit\n").await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exit_no_client_confirmed_stays_for_the_next_attach() {
    let server = server();
    let mut connection = connect(&server).await;
    // The call ends before its client reads the exit, as a connection that dies does.
    let ran = process(&mut connection, "echo gone; exit 6").await;
    let id = ran.id().expect("a Session");
    tokio::time::sleep(Duration::from_millis(500)).await;
    drop(ran);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let listed = connection.sessions().await.unwrap();
    let info = listed
        .iter()
        .find(|i| i.id == id)
        .expect("the Session stays");
    assert_eq!(info.exit.map(|e| e.as_shell_status()), Some(6));

    let mut ran = connection.attach_process(id).await.expect("attach");
    let (out, _, status) = collect(&mut ran).await;
    assert_eq!(out, "gone\n");
    assert_eq!(status.as_shell_status(), 6);
    gone(&mut connection, id).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_observer_reads_the_exit_and_leaves_it_for_the_sessions_client() {
    //! Verifies: API-chat-holds-one-restartable-claude API-sessions-resume-where-stopped
    let server = server();
    let mut connection = connect(&server).await;
    let ran = process(&mut connection, "echo observed; exit 7").await;
    let id = ran.id().expect("a Session");
    ran.detach().await;
    let mut observer_connection = connect(&server).await;
    let mut observer = observer_connection
        .observe_process(id)
        .await
        .expect("observe");
    let (out, _, status) = collect(&mut observer).await;
    assert_eq!((out.as_str(), status.as_shell_status()), ("observed\n", 7));
    drop(observer);
    tokio::time::sleep(Duration::from_millis(300)).await;
    // The client that comes after it still finds the Session, its output, and its exit.
    let mut ran = connection.attach_process(id).await.expect("attach");
    let (out, _, status) = collect(&mut ran).await;
    assert_eq!((out.as_str(), status.as_shell_status()), ("observed\n", 7));
    gone(&mut connection, id).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_watcher_confirms_the_exit_and_the_session_goes() {
    //! Verifies: API-sessions-resume-where-stopped
    let server = server();
    let mut connection = connect(&server).await;
    let ran = process(&mut connection, "echo watched; exit 8").await;
    let id = ran.id().expect("a Session");
    ran.detach().await;
    let mut watcher_connection = connect(&server).await;
    let mut watcher = watcher_connection.watch_process(id).await.expect("watch");
    let (out, _, status) = collect(&mut watcher).await;
    assert_eq!((out.as_str(), status.as_shell_status()), ("watched\n", 8));
    gone(&mut connection, id).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_end_of_the_server_ends_its_sessions() {
    let server = server();
    let mut connection = connect(&server).await;
    let ran = process(&mut connection, "while :; do sleep 0.1; done").await;
    let id = ran.id().expect("a Session");
    ran.detach().await;
    let terminal = connection.terminal("", SIZE).await.expect("terminal");
    let shell = terminal.id();
    drop(terminal);

    let sessions = server.sessions();
    tokio::task::spawn_blocking(move || sessions.end_all())
        .await
        .unwrap();
    let listed = connection.sessions().await.unwrap();
    for wanted in [id, shell] {
        let info = listed.iter().find(|i| i.id == wanted).expect("the Session");
        assert!(info.exit.is_some(), "Session {wanted} runs on: {info:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_ends_by_its_id_without_an_attach() {
    //! Verifies: API-sessions-resume-where-stopped G-22
    let server = server();
    let mut connection = connect(&server).await;
    let ran = process(
        &mut connection,
        "trap 'exit 7' TERM; while :; do sleep 0.1; done",
    )
    .await;
    let id = ran.id().expect("a Session");
    ran.detach().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    connection.kill(id, 0).await.expect("SIGTERM by default");
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let listed = connection.sessions().await.unwrap();
        let info = listed.iter().find(|s| s.id == id).expect("the Session");
        if let Some(exit) = info.exit {
            assert_eq!(exit.as_shell_status(), 7);
            break;
        }
        assert!(std::time::Instant::now() < deadline, "it runs on: {info:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // An ended Session, and an unknown one, are named.
    let ended = connection.kill(id, 0).await.unwrap_err().to_string();
    assert!(ended.contains("has ended"), "{ended}");
    let unknown = connection.kill(999, 0).await.unwrap_err().to_string();
    assert!(unknown.contains("999"), "{unknown}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interactive_shell_outlives_sigterm_and_ends_by_sighup() {
    //! The web UI ends a login shell with SIGHUP, since SIGTERM leaves it running.
    //! Verifies: API-sessions-resume-where-stopped G-22
    let server = server();
    let mut connection = connect(&server).await;
    let command = ["sh".to_string(), "-i".to_string()];
    let mut shell = connection
        .terminal_running("", SIZE, &command, "")
        .await
        .expect("terminal");
    let id = shell.id();
    // The shell computes the answer, so that the echo of the typed line does not match.
    shell.keys().write(b"echo up=$((40+2))\n").await.unwrap();
    read_until(&mut shell, "up=42").await;
    connection.kill(id, 15).await.expect("SIGTERM");
    shell.keys().write(b"echo on=$((40+3))\n").await.unwrap();
    read_until(&mut shell, "on=43").await;
    connection.kill(id, 1).await.expect("SIGHUP");
    let ended = async {
        loop {
            match shell.next().await.expect("terminal output") {
                Some(Event::Output(_)) => {}
                Some(Event::Exit(_)) => break,
                other => panic!("expected the exit, got {other:?}"),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), ended)
        .await
        .expect("SIGHUP ends the shell");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_watcher_sees_what_the_writer_sees_and_cannot_type() {
    //! Verifies: API-sessions-resume-where-stopped G-20
    let server = server();
    let mut writer_connection = connect(&server).await;
    let mut writer = writer_connection
        .terminal("", SIZE)
        .await
        .expect("terminal");
    let id = writer.id();
    let mut watcher_connection = connect(&server).await;
    let mut watcher = watcher_connection.watch(id, SIZE).await.expect("watch");

    // What a watcher types reaches nothing; what the writer types, both see.
    watcher.keys().write(b"echo fr''om-watcher\n").await.ok();
    writer.keys().write(b"echo fr''om-writer\n").await.unwrap();
    read_until(&mut writer, "from-writer\r\n").await;
    let seen = read_until(&mut watcher, "from-writer\r\n").await;
    assert!(!seen.contains("from-watcher"), "{seen}");

    let listed = writer_connection.sessions().await.unwrap();
    let info = listed.iter().find(|s| s.id == id).unwrap();
    assert!(info.attached, "{info:?}");
    assert_eq!(info.watchers, 1);

    // Both receive the exit.
    writer.keys().write(b"exit 6\n").await.unwrap();
    let mut ended = 0;
    for terminal in [&mut writer, &mut watcher] {
        loop {
            match terminal.next().await.expect("output") {
                Some(Event::Output(_)) => continue,
                Some(Event::Exit(status)) => {
                    assert_eq!(status.as_shell_status(), 6);
                    ended += 1;
                    break;
                }
                other => panic!("expected the exit, got {other:?}"),
            }
        }
    }
    assert_eq!(ended, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_watcher_that_falls_behind_loses_its_attach_and_the_writer_goes_on() {
    //! Verifies: API-sessions-resume-where-stopped G-20
    let server = server();
    let mut writer_connection = connect(&server).await;
    let mut ran = process(
        &mut writer_connection,
        "sleep 0.5; head -c 30000000 /dev/zero | tr '\\0' x",
    )
    .await;
    let id = ran.id().expect("a Session");
    let mut watcher_connection = connect(&server).await;
    // The watcher reads nothing while the command writes far more than its queue and the
    // windows of HTTP/2 hold together, a few MiB, however slow the machine.
    let mut watcher = watcher_connection.watch_process(id).await.expect("watch");
    let (out, _, status) = collect(&mut ran).await;
    assert_eq!(out.len(), 30_000_000);
    assert_eq!(status.as_shell_status(), 0);
    // Its stream ends without the whole output.
    let mut seen = 0;
    let ended = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match watcher.next().await {
                Ok(Some(ProcessEvent::Stdout(data))) => seen += data.len(),
                Ok(Some(ProcessEvent::Exit(_))) => return true,
                // The server says why it ended the attach.
                Err(e) => {
                    assert!(e.fell_behind(), "{e}");
                    return false;
                }
                other => panic!("expected the end of the attach, got {other:?}"),
            }
        }
    })
    .await
    .expect("the watcher's stream ended");
    assert!(!ended, "the watcher kept up with {seen} bytes");
    assert!(seen < 30_000_000, "the watcher kept up with {seen} bytes");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reattach_receives_the_kept_output_without_the_bytes_it_had() {
    //! Verifies: API-sessions-resume-where-stopped G-21
    let server = server();
    let mut connection = connect(&server).await;
    // Of 3,000,000 bytes the server keeps the last 1 MiB. A client that had 2,500,000 receives
    // the rest; one that had 1,500,000 receives all that was kept.
    for (had, expected) in [(2_500_000, 500_000), (1_500_000, 1024 * 1024)] {
        let ran = process(&mut connection, "head -c 3000000 /dev/zero | tr '\\0' x").await;
        let id = ran.id().expect("a Session");
        ran.detach().await;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !connection
            .sessions()
            .await
            .unwrap()
            .iter()
            .any(|s| s.id == id && s.exit.is_some())
        {
            assert!(
                std::time::Instant::now() < deadline,
                "the command did not end"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let mut again = connection
            .reattach_process(id, false, had)
            .await
            .expect("reattach");
        let (out, _, status) = collect(&mut again).await;
        assert_eq!(status.as_shell_status(), 0);
        assert_eq!(out.len(), expected, "after {had} bytes");
        assert_eq!(again.received(), 3_000_000);
    }

    // A client that attached later counts from where its kept output began, not from 0: a
    // reattach with its count sends nothing twice.
    let ran = process(
        &mut connection,
        "head -c 3000000 /dev/zero | tr '\\0' x; read l; printf done",
    )
    .await;
    let id = ran.id().expect("a Session");
    // The first client reads all of it, so that the later one attaches to what was kept.
    let mut ran = ran;
    while ran.received() < 3_000_000 {
        ran.next().await.unwrap().expect("output");
    }
    ran.detach().await;
    let mut late = connect(&server).await;
    let mut attached = late.attach_process(id).await.expect("attach");
    // It received at most the kept 1 MiB and what came after, yet counts to the end of all
    // 3,000,000 bytes.
    let mut seen = 0;
    tokio::time::timeout(Duration::from_secs(10), async {
        while attached.received() < 3_000_000 {
            match attached.next().await.unwrap() {
                Some(ProcessEvent::Stdout(data)) => seen += data.len(),
                other => panic!("expected output, got {other:?}"),
            }
        }
    })
    .await
    .expect("the count reached the end of the output");
    assert!(seen < 3_000_000, "{seen}");
    assert_eq!(attached.received(), 3_000_000);
    let after = attached.received();
    drop(attached);
    drop(late);
    // The server learns of the late client's end as its stream closes, a moment after the drop;
    // until then a reattach to write is refused as taken, by design.
    let mut again = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match connection.reattach_process(id, false, after).await {
                Err(brood_client::ClientError::Call(status))
                    if status.message() == brood_proto::TAKEN =>
                {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                other => break other.expect("reattach"),
            }
        }
    })
    .await
    .expect("the late client's attach ended");
    again.control().write(b"\n").await.unwrap();
    let (out, _, _) = collect(&mut again).await;
    assert_eq!(out, "done");
}
