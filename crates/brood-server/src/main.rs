//! `brood-server`, in one of its modes (API-server-relay-and-listen-ports):
//!
//! - `serve`: the Brood Server, which listens on its Unix socket and runs until the container
//!   stops; it returns at once where another one runs (§1, §2);
//! - `relay [--wait]`: joins standard input and output to the socket, for one Exec Tunnel, after
//!   one byte that says whether a server answered; `--wait` waits for one that starts (§4);
//! - `stop`: ends the running Brood Server (§9);
//! - `prune [--grace <seconds>]`: removes the folders of placed Brood Servers no process runs
//!   from, its own excepted, and keeps those younger than the grace, ten minutes by default.
//!   `brood-core` runs it as root without `--grace`; only a test passes one (G-20);
//! - no argument: serves one connection on standard input and output, without a socket. Only the
//!   test of the binary runs it, which needs no `/run/brood` of root's.
//!
//! Logs go to standard error only (§5).

use std::path::Path;

use brood_server::daemon::{self, RUN_DIR};
use brood_server::{BroodService, Identity, UNSET_VARIABLE, names_to_unset, serve};

/// The protocol version this binary speaks. The feature `protocol-mismatch` exists only so that
/// the integration tests can place a server that speaks another one
/// (API-server-relay-and-listen-ports §8).
const PROTOCOL_VERSION: u32 = if cfg!(feature = "protocol-mismatch") {
    brood_proto::PROTOCOL_VERSION + 1
} else {
    brood_proto::PROTOCOL_VERSION
};

fn main() -> std::process::ExitCode {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let result = match mode.as_str() {
        "relay" => {
            let wait = std::env::args().nth(2).as_deref() == Some("--wait");
            user_dir().and_then(|dir| daemon::relay(&dir, wait))
        }
        "stop" => user_dir().and_then(|dir| daemon::stop(&dir)).map(|_| ()),
        "prune" => grace().and_then(prune),
        "serve" => {
            unset_variables();
            user_dir().and_then(|dir| runtime(true).block_on(daemon::run(&dir, service())))
        }
        "" => {
            unset_variables();
            runtime(false).block_on(serve_stdio())
        }
        other => Err(format!(
            "unknown mode '{other}'; use serve, relay, stop, or prune"
        )),
    };
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("brood-server: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// The socket directory of this process's user, checked (API-server-relay-and-listen-ports §2).
fn user_dir() -> Result<std::path::PathBuf, String> {
    daemon::socket_dir(Path::new(RUN_DIR), rustix::process::getuid().as_raw())
}

/// The grace of `prune --grace <seconds>`, or the default.
fn grace() -> Result<std::time::Duration, String> {
    let args: Vec<String> = std::env::args().skip(2).collect();
    match args.as_slice() {
        [] => Ok(daemon::PRUNE_GRACE),
        // At most 2^32 - 1 seconds, which no clock compare overflows.
        [flag, seconds] if flag == "--grace" => seconds
            .parse::<u32>()
            .map(|s| std::time::Duration::from_secs(s.into()))
            .map_err(|_| format!("--grace takes seconds, not '{seconds}'")),
        _ => Err("prune takes only --grace <seconds>".into()),
    }
}

/// Removes the folders of old Brood Servers past `grace`, and names each on standard error
/// (G-20).
fn prune(grace: std::time::Duration) -> Result<(), String> {
    let own = std::env::current_exe()
        .map_err(|e| format!("cannot find this binary: {e}"))?
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let placed = Path::new(daemon::PLACED_DIR);
    for removed in daemon::prune(placed, Path::new("/proc"), &own, grace)? {
        eprintln!("brood-server: removed {}", removed.display());
    }
    Ok(())
}

fn service() -> BroodService {
    BroodService::new(PROTOCOL_VERSION, Identity::of_this_process())
}

/// Removes the variables `brood-core` names, before any thread runs or anything starts.
fn unset_variables() {
    if let Some(names) = std::env::var_os(UNSET_VARIABLE) {
        let names = names.to_string_lossy().into_owned();
        // SAFETY: no other thread runs yet, so nothing reads the environment meanwhile.
        unsafe {
            // A name with '=' or NUL is no variable, and removing it would panic.
            for name in names_to_unset(&names).filter(|n| !n.contains(['=', '\0'])) {
                std::env::remove_var(name);
            }
            std::env::remove_var(UNSET_VARIABLE);
        }
    }
}

/// A runtime on one thread. The standard streams are read on blocking threads; the socket of
/// `serve` and its handler of `SIGTERM` need the I/O driver, which brings tokio's signal driver and
/// its socket pair, a pair that listens on nothing. The timer paces `WatchPorts` and lets an idle
/// UDP peer go (API-daemon-holds-ports-both-ways §3); it holds no thread or socket of its own.
fn runtime(io: bool) -> tokio::runtime::Runtime {
    let mut builder = tokio::runtime::Builder::new_current_thread();
    builder.enable_time();
    if io {
        builder.enable_io();
    }
    builder.build().expect("a runtime starts")
}

async fn serve_stdio() -> Result<(), String> {
    let io = tokio::io::join(tokio::io::stdin(), tokio::io::stdout());
    serve(io, service()).await.map_err(|e| e.to_string())
}
