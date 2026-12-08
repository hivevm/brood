//! The test pattern of the golden path: the client and the Brood Server's service in one process,
//! joined by an in-memory duplex stream in place of the Exec Tunnel.
//! Verifies: API-server-relay-and-listen-ports G-1 G-2

use brood_client::{ClientError, Connection};
use brood_server::{BroodService, Identity, SERVER_VERSION, serve};

/// A connection to an in-process server that speaks `protocol_version`.
async fn connection(protocol_version: u32) -> Result<Connection, ClientError> {
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    let identity = Identity {
        os: "Testix (x86_64)".into(),
        user: "tester".into(),
    };
    tokio::spawn(serve(
        server_end,
        BroodService::new(protocol_version, identity),
    ));
    Connection::connect(client_end).await
}

#[tokio::test]
async fn handshake_reports_the_server() {
    let connection = connection(brood_proto::PROTOCOL_VERSION)
        .await
        .expect("handshake");
    let hello = connection.hello();
    assert_eq!(hello.protocol_version, brood_proto::PROTOCOL_VERSION);
    assert_eq!(hello.server_version, SERVER_VERSION);
    assert_eq!(hello.os, "Testix (x86_64)");
    assert_eq!(hello.user, "tester");
}

#[tokio::test]
async fn handshake_refuses_another_protocol_version_and_names_both() {
    let other = brood_proto::PROTOCOL_VERSION + 1;
    let error = match connection(other).await {
        Ok(_) => panic!("the client accepted protocol {other}"),
        Err(error) => error,
    };
    assert!(
        matches!(error, ClientError::ProtocolMismatch { client, server, sessions: 0, .. }
        if client == brood_proto::PROTOCOL_VERSION && server == other)
    );
    // The message names both versions, the Sessions, and the command that restarts the server
    // (API-server-relay-and-listen-ports §8).
    let message = error.to_string();
    assert!(message.contains("0 Session(s)"), "{message}");
    assert!(message.contains("brood restart-server"), "{message}");
    assert!(message.contains(SERVER_VERSION), "{message}");
    assert!(
        message.contains(&format!("protocol {}", brood_proto::PROTOCOL_VERSION)),
        "{message}"
    );
    assert!(message.contains(&format!("protocol {other}")), "{message}");
}

#[tokio::test]
async fn one_session_carries_a_thousand_pings() {
    let mut connection = connection(brood_proto::PROTOCOL_VERSION)
        .await
        .expect("handshake");
    for sequence in 0..1_000 {
        assert_eq!(connection.ping(sequence).await.expect("ping"), sequence);
    }
}
