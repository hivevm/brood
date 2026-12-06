//! Forwarded ports in one process: a host listener of the client, the call `Connect` over an
//! in-memory duplex stream in place of the Exec Tunnel, and the Brood Server connecting to a
//! local server. The test against a real container is in `crates/brood-cli/tests/workspaces.rs`.
//! Verifies: API-ports-forwarded-through-tunnel

use std::time::Duration;

use brood_client::Connection;
use brood_client::forward::{listen, serve};
use brood_server::{BroodService, Identity};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn connection() -> Connection {
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    let service = BroodService::new(brood_proto::PROTOCOL_VERSION, Identity::of_this_process());
    tokio::spawn(brood_server::serve(server_end, service));
    Connection::connect(client_end).await.expect("handshake")
}

/// A server on 127.0.0.1 that answers each line with the line in upper case, then closes.
async fn upper_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut received = Vec::new();
                socket.read_to_end(&mut received).await.unwrap();
                socket
                    .write_all(&received.to_ascii_uppercase())
                    .await
                    .unwrap();
            });
        }
    });
    port
}

#[tokio::test(flavor = "multi_thread")]
async fn bytes_cross_both_ways_and_each_side_closes_the_other() {
    let connection = connection().await;
    let target = upper_server().await;
    // The host side listens elsewhere here, since the target holds its port on this machine.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = listener.local_addr().unwrap().port();
    tokio::spawn(async move { serve(&connection, listener, target, |_| {}).await });

    for round in 0..3 {
        let mut socket = TcpStream::connect(("127.0.0.1", host)).await.unwrap();
        let sent = format!("hello {round} through the tunnel\n").repeat(2000);
        socket.write_all(sent.as_bytes()).await.unwrap();
        // The end of the host's sending reaches the server inside, which answers and closes.
        socket.shutdown().await.unwrap();
        let mut answer = String::new();
        tokio::time::timeout(Duration::from_secs(10), socket.read_to_string(&mut answer))
            .await
            .expect("the answer and the close came through")
            .unwrap();
        assert_eq!(answer, sent.to_uppercase());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_port_is_named_and_a_taken_host_port_too() {
    let connection = connection().await;
    // A port nothing listens on: bound, then given up.
    let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let nothing = free.local_addr().unwrap().port();
    drop(free);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = listener.local_addr().unwrap().port();
    let (failed, mut failures) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        serve(&connection, listener, nothing, move |e| {
            let _ = failed.send(e);
        })
        .await
    });
    let mut socket = TcpStream::connect(("127.0.0.1", host)).await.unwrap();
    let mut answer = Vec::new();
    let _ = socket.read_to_end(&mut answer).await;
    assert!(answer.is_empty());
    let failure = tokio::time::timeout(Duration::from_secs(10), failures.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(failure.contains(&nothing.to_string()), "{failure}");

    // A host port that is taken is named, and nothing is forwarded elsewhere.
    let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = taken.local_addr().unwrap().port();
    let error = listen(port).await.unwrap_err().to_string();
    assert!(error.contains(&format!("127.0.0.1:{port}")), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_holder_gives_a_result_per_port_and_closes_every_listener_when_the_tunnel_ends() {
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    let service = BroodService::new(brood_proto::PROTOCOL_VERSION, Identity::of_this_process());
    let server = tokio::spawn(brood_server::serve(server_end, service));
    let connection = Connection::connect(client_end).await.expect("handshake");

    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = taken.local_addr().unwrap().port();
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let open = free.local_addr().unwrap().port();
    drop(free);

    let mut opened = brood_client::forward::open(&[busy, open]).await;
    let results = opened.results().to_vec();
    assert_eq!(results[0].0, busy);
    assert!(
        results[0]
            .1
            .as_deref()
            .unwrap_or("")
            .contains(&busy.to_string()),
        "{results:?}"
    );
    assert_eq!(results[1], (open, None));
    assert_eq!(opened.first_taken().map(|t| t.port), Some(busy));
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", open)).is_err(),
        "the open port is not held"
    );

    let holding = tokio::spawn(async move {
        opened
            .hold(&connection, Duration::from_millis(100), |_| {})
            .await
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    // The tunnel ends, as when the Workspace stops: the ping fails and the listener closes.
    server.abort();
    let ended = tokio::time::timeout(Duration::from_secs(10), holding)
        .await
        .expect("the holder ended")
        .unwrap();
    assert!(
        matches!(ended, brood_client::forward::Ended::Stopped),
        "{ended:?}"
    );
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", open)).is_ok(),
        "the listener stayed open"
    );
    drop(taken);
}
