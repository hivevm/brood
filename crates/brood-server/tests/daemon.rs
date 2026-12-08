//! The Brood Server of `serve` in one process with its clients: it listens on the socket of its
//! user's directory, serves several connections at once, reports its process id to each, and a
//! second server of the same directory gives way to the first.
//! Verifies: API-server-relay-and-listen-ports Q-3

use std::path::PathBuf;
use std::time::Duration;

use brood_client::Connection;
use brood_server::daemon::{self, SOCKET};
use brood_server::{BroodService, Identity};

fn service() -> BroodService {
    BroodService::new(
        brood_proto::PROTOCOL_VERSION,
        Identity {
            os: "Testix (x86_64)".into(),
            user: "tester".into(),
        },
    )
}

/// A fresh socket directory of this user under a temporary base.
fn user_dir(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("brood-daemon-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    daemon::socket_dir(&base, rustix::process::getuid().as_raw()).expect("a socket directory")
}

/// A Connection over a new stream to the socket of `dir`, once the server listens.
async fn connect(dir: &std::path::Path) -> Connection {
    let socket = dir.join(SOCKET);
    for _ in 0..250 {
        if let Ok(stream) = tokio::net::UnixStream::connect(&socket).await {
            return Connection::connect(stream).await.expect("handshake");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("no server listens on {}", socket.display());
}

#[tokio::test]
async fn connections_one_after_the_other_and_at_once_reach_the_same_server() {
    let dir = user_dir("same");
    tokio::spawn({
        let dir = dir.clone();
        async move { daemon::run(&dir, service()).await }
    });

    let first = connect(&dir).await;
    let pid = first.hello().pid;
    assert_eq!(pid, std::process::id());
    drop(first);

    // The server outlives the connection that went, and serves two at once.
    let mut a = connect(&dir).await;
    let mut b = connect(&dir).await;
    assert_eq!(a.hello().pid, pid);
    assert_eq!(b.hello().pid, pid);
    for sequence in 0..100 {
        assert_eq!(a.ping(sequence).await.expect("ping a"), sequence);
        assert_eq!(b.ping(sequence).await.expect("ping b"), sequence);
    }
    assert_eq!(a.hello().sessions, 0);
}

#[tokio::test]
async fn a_second_server_of_the_same_directory_gives_way() {
    let dir = user_dir("second");
    let first = tokio::spawn({
        let dir = dir.clone();
        async move { daemon::run(&dir, service()).await }
    });
    let _session = connect(&dir).await;
    // The first holds the lock, so the second returns at once and leaves the socket alone.
    tokio::time::timeout(Duration::from_secs(5), daemon::run(&dir, service()))
        .await
        .expect("the second server returns")
        .expect("without an error");
    assert!(!first.is_finished(), "the first server ended");
    let mut again = connect(&dir).await;
    assert_eq!(again.ping(7).await.expect("ping"), 7);
}

#[tokio::test]
async fn a_socket_left_by_a_killed_server_is_replaced() {
    let dir = user_dir("stale");
    // A socket file nobody serves, as a killed server leaves it.
    let stale = std::os::unix::net::UnixListener::bind(dir.join(SOCKET)).unwrap();
    drop(stale);
    tokio::spawn({
        let dir = dir.clone();
        async move { daemon::run(&dir, service()).await }
    });
    let mut connection = connect(&dir).await;
    assert_eq!(connection.ping(1).await.expect("ping"), 1);
}

#[tokio::test]
async fn stop_asks_on_the_socket_and_the_server_ends_with_its_sessions() {
    //! Verifies: API-server-relay-and-listen-ports
    let dir = user_dir("stop");
    let service = service();
    let sessions = service.sessions();
    let server = tokio::spawn({
        let dir = dir.clone();
        async move { daemon::run(&dir, service).await }
    });
    let mut connection = connect(&dir).await;
    let argv = ["sleep".to_string(), "300".to_string()];
    let running = connection
        .run_session(&argv, &[], "", false)
        .await
        .expect("a Session");
    running.detach().await;
    assert_eq!(sessions.len(), 1);

    // No signal: the request goes on the socket, as under an engine that keeps execs apart.
    let stopped = tokio::task::spawn_blocking({
        let dir = dir.clone();
        move || daemon::stop(&dir)
    })
    .await
    .unwrap();
    assert_eq!(stopped, Ok(true));
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .expect("the server ended")
        .unwrap()
        .expect("without an error");
    let listed = sessions.list();
    assert!(listed[0].exit.is_some(), "the Session runs on: {listed:?}");
    assert!(!dir.join(SOCKET).exists(), "the socket stays");
}
