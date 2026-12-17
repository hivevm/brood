//! What the tests of more than one crate share. The tests of `brood-api` include it by its path.

use std::sync::atomic::{AtomicU32, Ordering};

/// The ports handed out: below the default ephemeral ranges of Linux and macOS, from which the
/// system takes a port for each client and each bind to port 0, and below the fixed ports of the
/// tests of `brood-cli`.
const FIRST: u32 = 10_000;
const COUNT: u32 = 8_000;

/// A TCP port of 127.0.0.1 that nothing listens on now. This process hands it out once, and by
/// default the system gives it to nobody; only a program that asks for it by number can take it
/// before the test does. Where a process starts in the range follows from its id, so that two
/// test processes at once seldom meet.
///
/// A test that wants a taken port binds port 0 and keeps it: Brood moves from a taken port to the
/// next one, which here may be another test's.
pub fn free_port() -> u16 {
    static TRIED: AtomicU32 = AtomicU32::new(0);
    let start = std::process::id() % (COUNT / 50) * 50;
    loop {
        let tried = TRIED.fetch_add(1, Ordering::Relaxed);
        assert!(tried < COUNT, "no free port left for the tests");
        let port = (FIRST + (start + tried) % COUNT) as u16;
        // The probe never listens: a child another test forks holds a copy of it until its exec,
        // and a copy that listens would keep the port from the test.
        let probe = tokio::net::TcpSocket::new_v4().unwrap();
        probe.set_reuseaddr(true).unwrap();
        if probe.bind(([127, 0, 0, 1], port).into()).is_ok() {
            return port;
        }
    }
}
