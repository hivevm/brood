//! Forwarded ports in one process: a host listener of the client, the call `Connect` over an
//! in-memory duplex stream in place of the Exec Tunnel, and the Brood Server connecting to a
//! local server. The test against a real container is in `crates/brood-cli/tests/workspaces.rs`.
//! Verifies: API-daemon-exposes-app-ports

mod common;

use std::time::Duration;

use brood_client::Connection;
use brood_client::forward::{Auto, Ended, Notice, Rule, hold, listen, serve};
use brood_server::{BroodService, Identity};
use common::free_port;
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
    let nothing = free_port();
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

/// The holder's notices, as a test reads them.
fn notices() -> (
    impl FnMut(Notice) + Send + 'static,
    tokio::sync::mpsc::UnboundedReceiver<Notice>,
) {
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    (
        move |notice| {
            let _ = sender.send(notice);
        },
        receiver,
    )
}

/// The next notice that `wanted` takes, within five seconds.
async fn next_notice(
    notices: &mut tokio::sync::mpsc::UnboundedReceiver<Notice>,
    wanted: impl Fn(&Notice) -> bool,
) -> Notice {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let notice = notices.recv().await.expect("the holder runs");
            if wanted(&notice) {
                return notice;
            }
        }
    })
    .await
    .expect("the notice came")
}

#[tokio::test(flavor = "multi_thread")]
async fn named_ports_take_the_next_free_host_port_unless_required_and_close_with_the_tunnel() {
    //! Verifies: API-daemon-exposes-app-ports G-18
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    let service = BroodService::new(brood_proto::PROTOCOL_VERSION, Identity::of_this_process());
    let server = tokio::spawn(brood_server::serve(server_end, service));
    let connection = Connection::connect(client_end).await.expect("handshake");

    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = taken.local_addr().unwrap().port();
    let required = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let busy_required = required.local_addr().unwrap().port();
    let open = free_port();
    let rule = move |port: u16| Rule {
        label: (port == open).then(|| "App".to_string()),
        auto: Auto::Ignore,
        require_local_port: port == busy_required,
        protocol: (port == open).then(|| "https".to_string()),
        host_port: None,
        address: None,
    };
    let (report, mut notices) = notices();
    let named = [open, busy, busy_required];
    let holding = tokio::spawn(async move {
        hold(
            &connection,
            &named,
            rule,
            Duration::from_millis(100),
            report,
        )
        .await
    });
    let mut forwards = Vec::new();
    for _ in 0..3 {
        match next_notice(&mut notices, |n| matches!(n, Notice::Opened { .. })).await {
            Notice::Opened { forward, notify } => {
                assert!(notify, "a named port is told");
                forwards.push(forward);
            }
            _ => unreachable!(),
        }
    }
    let of = |port| forwards.iter().find(|f| f.port == port).unwrap().clone();
    let opened = of(open);
    assert_eq!(opened.host_port, Some(open));
    assert_eq!(opened.label.as_deref(), Some("App"));
    assert_eq!(opened.protocol.as_deref(), Some("https"));
    assert!(!opened.found);
    // A taken host port falls back to a free one above it.
    let moved = of(busy);
    assert!(moved.host_port.unwrap() > busy, "{moved:?}");
    assert!(moved.error.is_none());
    // requireLocalPort serves none, and names the port.
    let refused = of(busy_required);
    assert_eq!(refused.host_port, None);
    let error = refused.error.unwrap();
    assert!(
        error.contains(&format!("127.0.0.1:{busy_required}")),
        "{error}"
    );
    assert!(error.contains("requireLocalPort"), "{error}");
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", open)).is_err(),
        "the open port is not held"
    );

    // The tunnel ends, as when the Workspace stops: the ping fails and the listeners close.
    server.abort();
    let ended = tokio::time::timeout(Duration::from_secs(10), holding)
        .await
        .expect("the holder ended")
        .unwrap();
    assert!(matches!(ended, Ended::Stopped), "{ended:?}");
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", open)).is_ok(),
        "the listener stayed open"
    );
    drop((taken, required));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_exposed_on_an_address_is_served_there_alone_and_one_the_host_lacks_is_named() {
    //! Verifies: API-daemon-exposes-app-ports G-42
    let connection = connection().await;
    let inside = upper_server().await;
    let host = free_port();
    // An address of the documentation's range, which no host holds.
    let lacked: std::net::IpAddr = "192.0.2.1".parse().unwrap();
    let gone = free_port();
    let at: std::net::IpAddr = "127.0.0.2".parse().unwrap();
    let rule = move |port: u16| Rule {
        require_local_port: true,
        host_port: Some(if port == inside { host } else { gone }),
        address: Some(if port == inside { at } else { lacked }),
        ..Rule::default()
    };
    let (report, mut notices) = notices();
    let named = [inside, gone];
    tokio::spawn(async move {
        hold(
            &connection,
            &named,
            rule,
            Duration::from_millis(100),
            report,
        )
        .await
    });
    let mut forwards = Vec::new();
    for _ in 0..2 {
        if let Notice::Opened { forward, .. } =
            next_notice(&mut notices, |n| matches!(n, Notice::Opened { .. })).await
        {
            forwards.push(forward);
        }
    }
    let served = forwards.iter().find(|f| f.port == inside).unwrap();
    assert_eq!((served.host_port, served.address), (Some(host), Some(at)));
    let mut socket = TcpStream::connect((at, host)).await.unwrap();
    socket.write_all(b"exposed").await.unwrap();
    socket.shutdown().await.unwrap();
    let mut answer = String::new();
    socket.read_to_string(&mut answer).await.unwrap();
    assert_eq!(answer, "EXPOSED");
    // The loopback's own address at that port is not held.
    assert!(std::net::TcpListener::bind(("127.0.0.1", host)).is_ok());
    let failed = forwards.iter().find(|f| f.port == gone).unwrap();
    let error = failed.error.as_deref().unwrap_or_default();
    assert!(failed.host_port.is_none(), "{failed:?}");
    assert!(error.contains(&format!("192.0.2.1:{gone}")), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_a_process_opens_is_served_until_it_stops_and_an_ignored_one_is_not() {
    //! Verifies: API-daemon-exposes-app-ports G-18
    let connection = connection().await;
    // Servers of the "Workspace": in this test, on this machine, so that the host port of each is
    // taken and the holder serves the next free one. The system gives neither port to another
    // program by default, which would keep the port open after its server stopped. The range is
    // this test's alone: above what `free_port` hands out, and below the ports of `udp_echo`, whose
    // test takes a TCP port of the same number for its own.
    let first = 19000 + (std::process::id() % 900) as u16;
    let mut found = None;
    for port in first..20000 {
        if let Ok(bound) = TcpListener::bind(("127.0.0.1", port)).await {
            found = Some(bound);
            break;
        }
    }
    let found = found.expect("a free port");
    let port = found.local_addr().unwrap().port();
    let ignored = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ignored_port = ignored.local_addr().unwrap().port();
    let serving = tokio::spawn(async move {
        loop {
            let (mut socket, _) = found.accept().await.unwrap();
            tokio::spawn(async move {
                let mut received = Vec::new();
                socket.read_to_end(&mut received).await.unwrap();
                let _ = socket.write_all(&received.to_ascii_uppercase()).await;
            });
        }
    });
    // Only these two ports have rules that forward or ignore; every other port of this machine
    // is ignored too.
    let rule = move |p: u16| Rule {
        label: (p == port).then(|| "found".to_string()),
        auto: if p == port {
            Auto::Notify
        } else {
            Auto::Ignore
        },
        ..Rule::default()
    };
    let (report, mut notices) = notices();
    let holding = tokio::spawn(async move {
        hold(&connection, &[], rule, Duration::from_millis(200), report).await
    });

    // Found and served within two seconds, with a notice.
    let opened = next_notice(&mut notices, |n| {
        matches!(n, Notice::Opened { forward, .. } if forward.port == port || forward.port == ignored_port)
    })
    .await;
    let Notice::Opened { forward, notify } = opened else {
        unreachable!()
    };
    assert_eq!(forward.port, port, "the ignored port was served");
    assert!(notify && forward.found);
    let host = forward.host_port.expect("served");
    assert_ne!(host, port);
    let mut socket = TcpStream::connect(("127.0.0.1", host)).await.unwrap();
    socket.write_all(b"found\n").await.unwrap();
    socket.shutdown().await.unwrap();
    let mut answer = String::new();
    tokio::time::timeout(Duration::from_secs(10), socket.read_to_string(&mut answer))
        .await
        .expect("the answer came through")
        .unwrap();
    assert_eq!(answer, "FOUND\n");

    // It stops listening: its host port closes.
    serving.abort();
    let _ = serving.await;
    let closed = next_notice(&mut notices, |n| matches!(n, Notice::Closed { .. })).await;
    assert_eq!(closed, Notice::Closed { port, udp: false });
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", host)).is_ok(),
        "the host port stayed open"
    );
    holding.abort();
    drop(ignored);
}

/// A UDP echo on 127.0.0.1 that answers each datagram with it in upper case, to its sender. It
/// binds a port below the ephemeral range, as a server does: a UDP port in that range is taken
/// for a client's.
async fn udp_echo() -> (u16, tokio::task::JoinHandle<()>) {
    let first = 20000 + (std::process::id() % 5000) as u16;
    let mut socket = None;
    for port in first..30000 {
        if let Ok(bound) = tokio::net::UdpSocket::bind(("127.0.0.1", port)).await {
            socket = Some(bound);
            break;
        }
    }
    let socket = socket.expect("a free UDP port below the ephemeral range");
    let port = socket.local_addr().unwrap().port();
    let echo = tokio::spawn(async move {
        let mut buffer = [0u8; 2048];
        loop {
            let (n, from) = socket.recv_from(&mut buffer).await.unwrap();
            let _ = socket
                .send_to(&buffer[..n].to_ascii_uppercase(), from)
                .await;
        }
    });
    (port, echo)
}

/// Sends `text` from `client` to `host` until the answer comes, as UDP may lose the first.
async fn ask(client: &tokio::net::UdpSocket, host: u16, text: &str) -> String {
    let mut buffer = [0u8; 2048];
    for _ in 0..20 {
        client
            .send_to(text.as_bytes(), ("127.0.0.1", host))
            .await
            .unwrap();
        if let Ok(Ok(n)) =
            tokio::time::timeout(Duration::from_millis(250), client.recv(&mut buffer)).await
        {
            return String::from_utf8_lossy(&buffer[..n]).into_owned();
        }
    }
    panic!("no answer to {text:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_udp_port_carries_each_host_clients_datagrams_and_answers_to_it() {
    //! Verifies: API-daemon-exposes-app-ports G-18
    let connection = connection().await;
    let (port, _echo) = udp_echo().await;
    let rule = move |p: u16| Rule {
        auto: Auto::Ignore,
        protocol: (p == port).then(|| "udp".to_string()),
        ..Rule::default()
    };
    let (report, mut notices) = notices();
    let holding = tokio::spawn(async move {
        hold(
            &connection,
            &[port],
            rule,
            Duration::from_millis(200),
            report,
        )
        .await
    });
    let Notice::Opened { forward, .. } =
        next_notice(&mut notices, |n| matches!(n, Notice::Opened { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(forward.protocol.as_deref(), Some("udp"));
    // The echo holds the port on this machine: the next free one serves it.
    let host = forward.host_port.expect("served");
    assert_ne!(host, port);

    // Two clients at once, each answered on its own.
    let first = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let second = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (a, b) = tokio::join!(ask(&first, host, "first"), ask(&second, host, "second"));
    assert_eq!(a, "FIRST");
    assert_eq!(b, "SECOND");
    assert_eq!(ask(&first, host, "again").await, "AGAIN");
    holding.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_udp_port_a_process_binds_is_found_and_served() {
    //! Verifies: API-daemon-exposes-app-ports G-18
    let connection = connection().await;
    let (port, echo) = udp_echo().await;
    let rule = move |p: u16| Rule {
        auto: if p == port {
            Auto::Silent
        } else {
            Auto::Ignore
        },
        ..Rule::default()
    };
    let (report, mut notices) = notices();
    let holding = tokio::spawn(async move {
        hold(&connection, &[], rule, Duration::from_millis(200), report).await
    });
    let Notice::Opened { forward, notify } = next_notice(
        &mut notices,
        |n| matches!(n, Notice::Opened { forward, .. } if forward.port == port),
    )
    .await
    else {
        unreachable!()
    };
    assert!(
        forward.found && !notify,
        "a silent port is served without a notice"
    );
    assert_eq!(forward.protocol.as_deref(), Some("udp"));
    let client = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let host = forward.host_port.unwrap();
    assert_eq!(ask(&client, host, "found").await, "FOUND");

    // The echo's socket closes: the notice follows the close of the host's socket.
    echo.abort();
    let _ = echo.await;
    let closed = next_notice(&mut notices, |n| matches!(n, Notice::Closed { .. })).await;
    assert_eq!(closed, Notice::Closed { port, udp: true });
    assert!(
        std::net::UdpSocket::bind(("127.0.0.1", host)).is_ok(),
        "the host's socket stayed bound"
    );
    holding.abort();
}

/// A port on the container's loopback reaches the host's: each connection is carried to the
/// host's server, and one the host refuses is closed at once.
#[tokio::test]
async fn a_port_of_the_host_is_reached_from_the_container_and_a_refused_one_closes() {
    //! Verifies: SEC-host-ports-refuse-the-engine G-25
    let host = upper_server().await;
    let inside = free_port();
    let connection = connection().await;
    let (opened, mut is_open) = tokio::sync::oneshot::channel();
    let failures = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let reported = failures.clone();
    let held = {
        let connection = connection.clone_handle();
        tokio::spawn(async move {
            brood_client::forward::reach_host_at(
                &connection,
                inside,
                ([127, 0, 0, 1], host).into(),
                move || {
                    let _ = opened.send(());
                },
                move |e| reported.lock().unwrap().push(e),
            )
            .await
        })
    };
    (&mut is_open).await.unwrap();
    for _ in 0..2 {
        let mut socket = TcpStream::connect(("127.0.0.1", inside)).await.unwrap();
        socket.write_all(b"from the workspace").await.unwrap();
        socket.shutdown().await.unwrap();
        let mut answer = String::new();
        socket.read_to_string(&mut answer).await.unwrap();
        assert_eq!(answer, "FROM THE WORKSPACE");
    }
    // A second listener on the same port in the container fails at once, by name.
    let taken = brood_client::forward::reach_host(&connection, inside, || {}, |_| {}).await;
    assert!(taken.unwrap_err().contains(&inside.to_string()));
    // The end of the call closes the listener in the container: its port is free again.
    held.abort();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while std::net::TcpListener::bind(("127.0.0.1", inside)).is_err() {
        assert!(
            std::time::Instant::now() < deadline,
            "the listener stayed open"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // A host that refuses: the connection in the container closes without a byte.
    let refused = free_port();
    let closed_port = free_port();
    let (opened, is_open) = tokio::sync::oneshot::channel();
    let reported = failures.clone();
    let held = {
        let connection = connection.clone_handle();
        tokio::spawn(async move {
            brood_client::forward::reach_host_at(
                &connection,
                refused,
                ([127, 0, 0, 1], closed_port).into(),
                move || {
                    let _ = opened.send(());
                },
                move |e| reported.lock().unwrap().push(e),
            )
            .await
        })
    };
    is_open.await.unwrap();
    let mut socket = TcpStream::connect(("127.0.0.1", refused)).await.unwrap();
    let mut answer = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), socket.read_to_end(&mut answer))
        .await
        .expect("the refused connection closed")
        .ok();
    assert!(answer.is_empty());
    // The refusal is reported once the call ended, which may come after the socket closed.
    let reported = || {
        failures
            .lock()
            .unwrap()
            .iter()
            .any(|e| e.contains("refused"))
    };
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !reported() && std::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        failures
            .lock()
            .unwrap()
            .iter()
            .any(|e| e.contains("refused")),
        "{:?}",
        failures.lock().unwrap()
    );
    held.abort();
}

/// A server on 127.0.0.1 that answers `GET /_ping` as the container engine does while `engine`
/// is set, and with `404` otherwise. Any other connection gets its bytes back in upper case.
async fn fake_engine(engine: std::sync::Arc<std::sync::atomic::AtomicBool>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let engine = engine.clone();
            tokio::spawn(async move {
                let mut received = Vec::new();
                let mut buffer = [0u8; 1024];
                while !received.windows(4).any(|w| w == b"\r\n\r\n") {
                    match socket.read(&mut buffer).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => received.extend_from_slice(&buffer[..n]),
                    }
                }
                if !received.starts_with(b"GET /_ping ") {
                    let _ = socket.read_to_end(&mut received).await;
                    let _ = socket.write_all(&received.to_ascii_uppercase()).await;
                    return;
                }
                let answer: &[u8] = if engine.load(std::sync::atomic::Ordering::SeqCst) {
                    b"HTTP/1.1 200 OK\r\nApi-Version: 1.47\r\nDocker-Experimental: false\r\n\
                      Content-Length: 2\r\n\r\nOK"
                } else {
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"
                };
                let _ = socket.write_all(answer).await;
            });
        }
    });
    port
}

/// A host port where the container engine answers is refused by name at `Listen`, and again
/// before a connection is joined when the engine starts later; an ordinary server is joined.
#[tokio::test(flavor = "multi_thread")]
async fn a_host_port_where_the_engine_answers_is_refused_at_listen_and_before_a_connection() {
    // Verifies: SEC-host-ports-refuse-the-engine Q-1
    let connection = connection().await;

    // The engine answers at Listen: the port is refused, and nothing listens in the container.
    let engine = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let host = fake_engine(engine.clone()).await;
    let inside = free_port();
    let refused = tokio::time::timeout(
        Duration::from_secs(10),
        brood_client::forward::reach_host_at(
            &connection,
            inside,
            ([127, 0, 0, 1], host).into(),
            || panic!("a port of the engine was listened on"),
            |_| {},
        ),
    )
    .await
    .expect("the refusal came at once")
    .unwrap_err();
    assert!(refused.contains(&host.to_string()), "{refused}");
    assert!(refused.contains("engine"), "{refused}");
    assert!(std::net::TcpListener::bind(("127.0.0.1", inside)).is_ok());

    // An ordinary server is joined as before.
    engine.store(false, std::sync::atomic::Ordering::SeqCst);
    let (opened, is_open) = tokio::sync::oneshot::channel();
    let held = {
        let connection = connection.clone_handle();
        tokio::spawn(async move {
            brood_client::forward::reach_host_at(
                &connection,
                inside,
                ([127, 0, 0, 1], host).into(),
                move || {
                    let _ = opened.send(());
                },
                |_| {},
            )
            .await
        })
    };
    is_open.await.unwrap();
    let mut socket = TcpStream::connect(("127.0.0.1", inside)).await.unwrap();
    socket.write_all(b"from the workspace").await.unwrap();
    socket.shutdown().await.unwrap();
    let mut answer = String::new();
    socket.read_to_string(&mut answer).await.unwrap();
    assert_eq!(answer, "FROM THE WORKSPACE");

    // The engine starts later: the next connection is closed without a byte, and the port is
    // refused by name.
    engine.store(true, std::sync::atomic::Ordering::SeqCst);
    let mut socket = TcpStream::connect(("127.0.0.1", inside)).await.unwrap();
    let _ = socket.write_all(b"to the engine").await;
    let _ = socket.shutdown().await;
    let mut answer = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), socket.read_to_end(&mut answer))
        .await
        .expect("the connection closed")
        .ok();
    assert!(answer.is_empty(), "{}", String::from_utf8_lossy(&answer));
    let ended = tokio::time::timeout(Duration::from_secs(10), held)
        .await
        .expect("the port was refused")
        .unwrap()
        .unwrap_err();
    assert!(ended.contains(&host.to_string()), "{ended}");
    assert!(ended.contains("engine"), "{ended}");
}
