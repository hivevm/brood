//! What the tests of more than one crate share. The tests of `brood-api` include it by its path.

use std::sync::atomic::{AtomicU32, Ordering};

/// The ports handed out: below the ephemeral ranges of Linux and macOS, from which the system
/// takes a port for each client and each bind to port 0.
const FIRST: u32 = 10_000;
const COUNT: u32 = 10_000;

/// A TCP port of 127.0.0.1 that nothing listens on now, and that stays free until the test takes
/// it: the system gives it to nobody, and this process hands it out once. Where a process starts
/// in the range follows from its id, so that two test processes at once seldom meet.
pub fn free_port() -> u16 {
    static TRIED: AtomicU32 = AtomicU32::new(0);
    let start = std::process::id() % 200 * 50;
    loop {
        let tried = TRIED.fetch_add(1, Ordering::Relaxed);
        assert!(tried < COUNT, "no free port left for the tests");
        let port = (FIRST + (start + tried) % COUNT) as u16;
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}
