//! The ports processes in the container listen on, read from `/proc/net` and streamed as they
//! start and stop (API-daemon-holds-ports-both-ways §3). The server itself listens on no port.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use brood_proto::v1::{PortEvent, Transport};
use tokio::sync::mpsc;
use tonic::Status;

/// Where the kernel lists the sockets of the container's network namespace.
pub(crate) const PROC_NET: &str = "/proc/net";

/// The ports the kernel hands to sockets bound to none, as a client's.
pub(crate) const EPHEMERAL: &str = "/proc/sys/net/ipv4/ip_local_port_range";

/// How often the lists are read: at most once a second (§3).
pub(crate) const EVERY: Duration = Duration::from_secs(1);

/// The stream of port events, as the generated service returns it.
pub type WatchPortsStream = tokio_stream::wrappers::ReceiverStream<Result<PortEvent, Status>>;

/// The state of a TCP socket that listens, and of a UDP socket that is bound and not connected,
/// as `/proc/net` writes them (proc_net(5)).
const TCP_LISTEN: &str = "0A";
const UDP_UNCONNECTED: &str = "07";

/// The ports of one table of `/proc/net` whose sockets are in `state`.
fn ports(table: &str, state: &str) -> BTreeSet<u16> {
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let local = fields.nth(1)?;
            let socket_state = fields.nth(1)?;
            if socket_state != state {
                return None;
            }
            let (_, port) = local.rsplit_once(':')?;
            u16::from_str_radix(port, 16).ok().filter(|p| *p != 0)
        })
        .collect()
}

/// The range of `ip_local_port_range`, two numbers.
fn ephemeral(text: &str) -> Option<std::ops::RangeInclusive<u16>> {
    let mut numbers = text.split_whitespace().map(str::parse::<u16>);
    let (Some(Ok(from)), Some(Ok(to))) = (numbers.next(), numbers.next()) else {
        return None;
    };
    Some(from..=to)
}

/// The ports that listen now, TCP and UDP, over IPv4 and IPv6. A UDP port in `clients`, the
/// ephemeral range, is a client's socket, such as a resolver's, and no server's. A table that
/// cannot be read, as one of IPv6 in a kernel without it, lists none.
fn listening(dir: &Path, clients: Option<&std::ops::RangeInclusive<u16>>) -> BTreeSet<(i32, u16)> {
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    let mut found = BTreeSet::new();
    for (transport, names, state) in [
        (Transport::Tcp, ["tcp", "tcp6"], TCP_LISTEN),
        (Transport::Udp, ["udp", "udp6"], UDP_UNCONNECTED),
    ] {
        for name in names {
            for port in ports(&read(name), state) {
                if transport == Transport::Udp && clients.is_some_and(|c| c.contains(&port)) {
                    continue;
                }
                found.insert((transport as i32, port));
            }
        }
    }
    found
}

/// Streams each port that starts or stops listening in the tables under `dir`, read every
/// `every`, until the client drops the call. The first round names every port that listens.
pub(crate) fn watch(
    dir: impl Into<PathBuf>,
    every: Duration,
    own: Option<std::sync::Arc<crate::forward::Pending>>,
) -> WatchPortsStream {
    let dir = dir.into();
    let clients = std::fs::read_to_string(EPHEMERAL)
        .ok()
        .and_then(|text| ephemeral(&text));
    let (events, stream) = mpsc::channel(64);
    tokio::spawn(async move {
        let mut known = BTreeSet::new();
        let mut tick = tokio::time::interval(every);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let read = dir.clone();
            let range = clients.clone();
            // The server's own listeners of `Listen` are no port of the Workspace
            // (SEC-host-ports-refuse-the-engine §1). They are taken before and after the
            // read, so that a listener seen in the tables is one of them, even where its call
            // began or ended during the read.
            let before = own.as_ref().map(|own| own.own());
            let Ok(mut now) =
                tokio::task::spawn_blocking(move || listening(&read, range.as_ref())).await
            else {
                return;
            };
            if let (Some(before), Some(own)) = (before, &own) {
                let own = before.join(own.own());
                // A port a call binds is the server's where the bind succeeds, and a port of the
                // Workspace's where it fails: it keeps what it was in the round before.
                now.retain(|key @ (transport, port)| {
                    *transport != Transport::Tcp as i32
                        || !(own.listening.contains(port)
                            || own.binding.contains(port) && !known.contains(key))
                });
            }
            let stopped = known.difference(&now).map(|p| (*p, false));
            let started = now.difference(&known).map(|p| (*p, true));
            let changes: Vec<_> = stopped.chain(started).collect();
            for ((transport, port), listening) in changes {
                let event = PortEvent {
                    port: port.into(),
                    transport,
                    listening,
                };
                if events.send(Ok(event)).await.is_err() {
                    return;
                }
            }
            known = now;
        }
    });
    WatchPortsStream::new(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TCP: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 1 1 0 100 0 0 10 0
   1: 0100007F:A2B4 0100007F:1F90 01 00000000:00000000 00:00000000 00000000  1000        0 2 1 0 20 4 30 10 -1
";
    const TCP6: &str = "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 00000000000000000000000000000000:0BB8 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 3 1 0 100 0 0 10 0
";
    const UDP: &str = "   sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode ref pointer drops
  100: 00000000:14E9 00000000:0000 07 00000000:00000000 00:00000000 00000000  1000        0 4 2 0 0
  101: 0100007F:C350 08080808:0035 01 00000000:00000000 00:00000000 00000000  1000        0 5 2 0 0
";

    #[test]
    fn a_table_lists_the_ports_in_the_state_asked() {
        assert_eq!(ports(TCP, TCP_LISTEN), BTreeSet::from([8080]));
        assert_eq!(ports(TCP6, TCP_LISTEN), BTreeSet::from([3000]));
        // A connected UDP socket is a client's, not a server's.
        assert_eq!(ports(UDP, UDP_UNCONNECTED), BTreeSet::from([5353]));
        assert!(ports("", TCP_LISTEN).is_empty());
    }

    #[tokio::test]
    async fn the_servers_own_listener_of_listen_is_no_port_of_the_workspace() {
        //! Verifies: SEC-host-ports-refuse-the-engine G-25
        let dir = std::env::temp_dir().join(format!("brood-proc-own-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tcp"), TCP).unwrap();
        std::fs::write(dir.join("tcp6"), TCP6).unwrap();
        std::fs::write(dir.join("udp"), UDP).unwrap();
        let own = std::sync::Arc::new(crate::forward::Pending::default());
        let _listening = own.listen_on(8080);
        let mut events = watch(&dir, Duration::from_millis(10), Some(own));
        use tokio_stream::StreamExt;
        let mut seen = BTreeSet::new();
        for _ in 0..2 {
            let event = events.next().await.unwrap().unwrap();
            seen.insert(event.port);
        }
        assert_eq!(seen, BTreeSet::from([3000, 5353]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_listener_a_listen_call_opens_is_never_reported() {
        //! Verifies: SEC-host-ports-refuse-the-engine G-25
        let pending = std::sync::Arc::new(crate::forward::Pending::default());
        // A port below the ephemeral range, which the system gives to nobody else by default. The
        // socket that finds it never listens: a child another test forks holds a copy of it until
        // its exec, and a copy that listens would fail the bind of the call.
        let port = (9000 + (std::process::id() % 900) as u16..10000)
            .find(|port| {
                let probe = tokio::net::TcpSocket::new_v4().unwrap();
                probe.set_reuseaddr(true).unwrap();
                let address = (std::net::Ipv4Addr::LOCALHOST, *port).into();
                probe.bind(address).is_ok()
            })
            .expect("a free port");
        let mut events = watch(
            PROC_NET,
            Duration::from_millis(10),
            Some(std::sync::Arc::clone(&pending)),
        );
        let held = crate::forward::listen_call(port.into(), std::sync::Arc::clone(&pending))
            .await
            .unwrap();
        // Rounds during the call, and after it, whose listener closes as its stream drops.
        use tokio_stream::StreamExt;
        let mut held = Some(held);
        for _ in 0..2 {
            let until = tokio::time::Instant::now() + Duration::from_millis(150);
            while let Ok(Some(event)) = tokio::time::timeout_at(until, events.next()).await {
                let event = event.unwrap();
                assert!(
                    event.port != u32::from(port) || event.transport != Transport::Tcp as i32,
                    "{event:?}"
                );
            }
            held.take();
        }
    }

    #[tokio::test]
    async fn a_port_of_the_workspaces_stays_found_while_a_listen_call_fails_to_bind_it() {
        //! Verifies: SEC-host-ports-refuse-the-engine G-25
        let dir = std::env::temp_dir().join(format!("brood-proc-bind-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tcp"), TCP).unwrap();
        let pending = std::sync::Arc::new(crate::forward::Pending::default());
        let mut events = watch(
            &dir,
            Duration::from_millis(10),
            Some(std::sync::Arc::clone(&pending)),
        );
        use tokio_stream::StreamExt;
        let first = events.next().await.unwrap().unwrap();
        assert_eq!((first.port, first.listening), (8080, true));
        // A bind of 8080 fails on the Workspace's process, and one of 3000 has not ended yet.
        let _failing = pending.bind_on(8080);
        let _binding = pending.bind_on(3000);
        std::fs::write(dir.join("tcp6"), TCP6).unwrap();
        let quiet = tokio::time::timeout(Duration::from_millis(100), events.next()).await;
        assert!(quiet.is_err(), "{quiet:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_tables_of_a_folder_are_read_by_transport() {
        //! Verifies: API-daemon-holds-ports-both-ways G-18
        let dir = std::env::temp_dir().join(format!("brood-proc-net-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tcp"), TCP).unwrap();
        std::fs::write(dir.join("tcp6"), TCP6).unwrap();
        std::fs::write(dir.join("udp"), UDP).unwrap();
        let found = listening(&dir, None);
        assert_eq!(
            found,
            BTreeSet::from([
                (Transport::Tcp as i32, 3000),
                (Transport::Tcp as i32, 8080),
                (Transport::Udp as i32, 5353),
            ])
        );
        // A UDP port in the ephemeral range is a client's.
        let clients = ephemeral("32768\t60999\n").unwrap();
        assert_eq!(clients, 32768..=60999);
        assert!(ephemeral("nonsense").is_none());
        let without = listening(&dir, Some(&(5000..=6000)));
        assert!(!without.contains(&(Transport::Udp as i32, 5353)));
        assert!(without.contains(&(Transport::Tcp as i32, 3000)));
        let _ = std::fs::remove_dir_all(dir);
    }
}
