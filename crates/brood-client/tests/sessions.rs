//! Terminal Sessions in one process, after the test pattern of `handshake.rs`: several
//! connections to one Brood Server's service, each joined by an in-memory duplex stream, and a
//! real pseudo-terminal and shell of the user who runs the test.
//! Verifies: API-sessions-outlive-their-client G-14 G-15

use std::sync::Arc;
use std::time::Duration;

use brood_client::{Connection, Event, Size, Terminal};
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
    assert!(connection.sessions().await.unwrap().is_empty());
    assert!(
        connection.attach(id, SIZE).await.is_err(),
        "attached to a gone Session"
    );
}
