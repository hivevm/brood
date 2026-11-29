//! The terminal service in one process, after the test pattern of `handshake.rs`: a real
//! pseudo-terminal and login shell of the user who runs the test, behind an in-memory duplex
//! stream in place of the Exec Tunnel. The test against a real container is in
//! `crates/brood-cli/tests/exec_tunnel.rs`.
//! Verifies: G-6

use std::time::Duration;

use brood_client::{Event, ExitStatus, Session, Size, Terminal};
use brood_server::{BroodService, Identity, serve};

async fn session() -> Session {
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    let service = BroodService::new(brood_proto::PROTOCOL_VERSION, Identity::of_this_process());
    tokio::spawn(serve(server_end, service));
    Session::connect(client_end).await.expect("handshake")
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
    if tokio::time::timeout(Duration::from_secs(10), read)
        .await
        .is_err()
    {
        panic!("no {needle:?} within 10 s; the terminal showed {seen:?}");
    }
    seen
}

/// Reads the terminal until the shell ends, and returns how.
async fn read_exit(terminal: &mut Terminal) -> ExitStatus {
    let read = async {
        loop {
            match terminal.next().await.expect("terminal output") {
                Some(Event::Output(_)) => continue,
                Some(Event::Exit(status)) => return status,
                None => panic!("the terminal ended without an exit"),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), read)
        .await
        .expect("the shell ended within 10 s")
}

#[tokio::test(flavor = "multi_thread")]
async fn the_shell_runs_as_the_user_with_the_clients_term() {
    let user = Identity::of_this_process().user;
    let mut session = session().await;
    let mut terminal = session
        .terminal("xterm-brood", Size { rows: 24, cols: 80 })
        .await
        .expect("terminal");
    // The quotes keep the echo of the typed line from matching the expanded output.
    terminal
        .keys()
        .write(b"echo \"term=$TERM\" \"user=$(id -un)\"\n")
        .await
        .unwrap();
    read_until(&mut terminal, &format!("term=xterm-brood user={user}")).await;
    terminal.keys().write(b"exit\n").await.unwrap();
    assert_eq!(read_exit(&mut terminal).await.as_shell_status(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_resize_reaches_the_shell() {
    let mut session = session().await;
    let mut terminal = session
        .terminal("", Size { rows: 24, cols: 80 })
        .await
        .expect("terminal");
    let keys = terminal.keys();
    keys.write(b"stty size\n").await.unwrap();
    read_until(&mut terminal, "24 80").await;
    keys.resize(Size {
        rows: 33,
        cols: 111,
    })
    .await
    .unwrap();
    keys.write(b"stty size\n").await.unwrap();
    read_until(&mut terminal, "33 111").await;
    keys.write(b"exit\n").await.unwrap();
    read_exit(&mut terminal).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_terminal_ends_with_the_shells_exit_status() {
    let mut session = session().await;
    let mut terminal = session
        .terminal("", Size { rows: 24, cols: 80 })
        .await
        .expect("terminal");
    terminal.keys().write(b"exit 7\n").await.unwrap();
    assert_eq!(
        read_exit(&mut terminal).await,
        ExitStatus { code: 7, signal: 0 }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shell_killed_by_a_signal_reports_128_plus_it() {
    let mut session = session().await;
    let mut terminal = session
        .terminal("", Size { rows: 24, cols: 80 })
        .await
        .expect("terminal");
    terminal.keys().write(b"kill -KILL $$\n").await.unwrap();
    let status = read_exit(&mut terminal).await;
    assert_eq!(status, ExitStatus { code: 0, signal: 9 });
    assert_eq!(status.as_shell_status(), 137);
}
