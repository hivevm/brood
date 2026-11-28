//! The Brood Server binary over the pipes of a child process, as an exec gives them: it answers
//! the Handshake on its standard streams and holds no socket.
//! Verifies: API-grpc-over-exec-tunnel Q-5
//!
//! The child is started with std, not tokio::process: tokio's process feature brings its signal
//! driver, whose socket pair the binary built for this test would then hold too.

use std::fs::File;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use brood_client::Session;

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
    let mut server = Server(
        Command::new(env!("CARGO_BIN_EXE_brood-server"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start brood-server"),
    );
    let stdout = tokio::fs::File::from_std(File::from(std::os::fd::OwnedFd::from(
        server.0.stdout.take().unwrap(),
    )));
    let stdin = tokio::fs::File::from_std(File::from(std::os::fd::OwnedFd::from(
        server.0.stdin.take().unwrap(),
    )));
    let mut session = Session::connect(tokio::io::join(stdout, stdin))
        .await
        .expect("handshake");
    assert_eq!(
        session.hello().protocol_version,
        brood_proto::PROTOCOL_VERSION
    );
    assert_eq!(session.ping(7).await.expect("ping"), 7);

    let sockets: Vec<String> = std::fs::read_dir(format!("/proc/{}/fd", server.0.id()))
        .expect("the server's descriptors")
        .filter_map(|fd| std::fs::read_link(fd.ok()?.path()).ok())
        .map(|target| target.display().to_string())
        .filter(|target| target.starts_with("socket:"))
        .collect();
    assert!(sockets.is_empty(), "the server holds sockets: {sockets:?}");

    drop(session);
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
