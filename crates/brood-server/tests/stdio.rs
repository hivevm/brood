//! The Brood Server binary over the pipes of a child process, as an exec gives them: it answers
//! the Handshake on its standard streams, runs a terminal on its runtime without drivers, and
//! holds no socket.
//! Verifies: API-server-outlives-its-tunnel Q-5 G-6
//!
//! The child is started with std, not tokio::process: tokio's process feature brings its signal
//! driver. The binary builds its runtime without drivers, so it holds no socket pair even then;
//! this test checks that it does not.

use std::fs::File;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use brood_client::{Connection, Event, Size};

/// Kills the child when the test ends early.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[tokio::test]
async fn the_binary_serves_on_its_standard_streams_and_opens_no_socket() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_brood-server"));
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    // A connection leader without a controlling terminal, as runc starts every exec: a terminal
    // the server opens must then not become its own.
    // SAFETY: setsid is async-signal-safe and allocates nothing.
    unsafe {
        command.pre_exec(|| {
            rustix::process::setsid()?;
            Ok(())
        });
    }
    let mut server = Server(command.spawn().expect("start brood-server"));
    let stdout = tokio::fs::File::from_std(File::from(std::os::fd::OwnedFd::from(
        server.0.stdout.take().unwrap(),
    )));
    let stdin = tokio::fs::File::from_std(File::from(std::os::fd::OwnedFd::from(
        server.0.stdin.take().unwrap(),
    )));
    let mut connection = Connection::connect(tokio::io::join(stdout, stdin))
        .await
        .expect("handshake");
    assert_eq!(
        connection.hello().protocol_version,
        brood_proto::PROTOCOL_VERSION
    );
    assert_eq!(connection.ping(7).await.expect("ping"), 7);

    // A terminal, whose output a thread of the server sends through the runtime.
    let mut terminal = connection
        .terminal("", Size { rows: 24, cols: 80 })
        .await
        .expect("terminal");
    terminal.keys().write(b"exit 3\n").await.unwrap();
    let exit = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match terminal.next().await.expect("terminal output") {
                Some(Event::Output(_)) => continue,
                Some(Event::Exit(status)) => return status,
                Some(Event::TakenOver) => panic!("another client took the terminal over"),
                None => panic!("the terminal ended without an exit"),
            }
        }
    })
    .await
    .expect("the shell ended within 10 s");
    assert_eq!(exit.as_shell_status(), 3);

    let sockets: Vec<String> = std::fs::read_dir(format!("/proc/{}/fd", server.0.id()))
        .expect("the server's descriptors")
        .filter_map(|fd| std::fs::read_link(fd.ok()?.path()).ok())
        .map(|target| target.display().to_string())
        .filter(|target| target.starts_with("socket:"))
        .collect();
    assert!(sockets.is_empty(), "the server holds sockets: {sockets:?}");

    drop(terminal);
    drop(connection);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = server.0.try_wait().expect("wait") {
            assert!(status.success(), "{status}");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the server did not end when the client closed"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
