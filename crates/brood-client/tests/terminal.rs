//! The terminal service in one process, after the test pattern of `handshake.rs`: a real
//! pseudo-terminal and login shell of the user who runs the test, behind an in-memory duplex
//! stream in place of the Exec Tunnel. The test against a real container is in
//! `crates/brood-cli/tests/exec_tunnel.rs`.
//! Verifies: G-17

use std::time::Duration;

use brood_client::{Connection, Event, ExitStatus, Size, Terminal};
use brood_server::{BroodService, Identity, serve};

async fn connection() -> Connection {
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    let service = BroodService::new(brood_proto::PROTOCOL_VERSION, Identity::of_this_process());
    tokio::spawn(serve(server_end, service));
    Connection::connect(client_end).await.expect("handshake")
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
                Some(Event::TakenOver) => panic!("another client took the terminal over"),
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
    let mut connection = connection().await;
    let mut terminal = connection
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
    let mut connection = connection().await;
    let mut terminal = connection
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
    let mut connection = connection().await;
    let mut terminal = connection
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
    let mut connection = connection().await;
    let mut terminal = connection
        .terminal("", Size { rows: 24, cols: 80 })
        .await
        .expect("terminal");
    terminal.keys().write(b"kill -KILL $$\n").await.unwrap();
    let status = read_exit(&mut terminal).await;
    assert_eq!(status, ExitStatus { code: 0, signal: 9 });
    assert_eq!(status.as_shell_status(), 137);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_exit_comes_although_a_background_job_holds_the_terminal() {
    let mut connection = connection().await;
    let mut terminal = connection
        .terminal("", Size { rows: 24, cols: 80 })
        .await
        .expect("terminal");
    terminal.keys().write(b"sleep 30 & exit 2\n").await.unwrap();
    assert_eq!(read_exit(&mut terminal).await.as_shell_status(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_runs_in_the_terminal_in_place_of_the_shell() {
    let dir = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let dir = dir.display().to_string();
    let mut connection = connection().await;
    // Each argument arrives as it was given, spaces and quotes included.
    let command: Vec<String> = [
        "sh",
        "-c",
        "echo \"[$1] [$(pwd)] [$(tty)]\"; exit 4",
        "-",
        "a 'b'",
    ]
    .iter()
    .map(|w| w.to_string())
    .collect();
    let mut terminal = connection
        .terminal_running("", Size { rows: 24, cols: 80 }, &command, &dir)
        .await
        .expect("terminal");
    let seen = read_until(&mut terminal, "/dev/pts/").await;
    assert!(
        seen.contains(&format!("[a 'b'] [{dir}] [/dev/pts/")),
        "{seen:?}"
    );
    assert_eq!(read_exit(&mut terminal).await.as_shell_status(), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_the_shell_does_not_find_ends_with_127() {
    let mut connection = connection().await;
    let command = vec!["brood-no-such-program".to_string()];
    let mut terminal = connection
        .terminal_running("", Size { rows: 24, cols: 80 }, &command, "")
        .await
        .expect("terminal");
    assert_eq!(read_exit(&mut terminal).await.as_shell_status(), 127);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_shell_starts_in_its_folder_and_in_the_home_where_the_folder_is_gone() {
    let dir = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let dir = dir.display().to_string();
    let home = std::env::var("HOME").unwrap();
    for (cwd, expected) in [
        (dir.as_str(), dir.as_str()),
        ("/brood-no-such-folder", &home),
    ] {
        let mut connection = connection().await;
        let mut terminal = connection
            .terminal_running("", Size { rows: 24, cols: 80 }, &[], cwd)
            .await
            .expect("terminal");
        terminal
            .keys()
            .write(b"echo \"in [$(pwd)] [$((6*7))]\"; exit\n")
            .await
            .unwrap();
        let seen = read_until(&mut terminal, "[42]").await;
        assert!(
            seen.contains(&format!("in [{expected}]")),
            "{cwd}: {seen:?}"
        );
    }
    // A command in a folder that is gone is refused, as before.
    let mut connection = connection().await;
    let command = vec!["true".to_string()];
    let opened = connection
        .terminal_running(
            "",
            Size { rows: 24, cols: 80 },
            &command,
            "/brood-no-such-folder",
        )
        .await;
    assert!(opened.is_err());
}
