//! `brood-server`, in one of its modes (API-server-outlives-its-tunnel):
//!
//! - `serve`: the Brood Server, which listens on its Unix socket and runs until the container
//!   stops; it returns at once where another one runs (§1, §2);
//! - `relay`: joins standard input and output to the socket, for one Exec Tunnel (§4);
//! - `stop`: ends the running Brood Server (§9);
//! - no argument: serves one connection on standard input and output, as an image built from
//!   `scratch` runs it in the tests (Q-5).
//!
//! Logs go to standard error only (§5).

use std::path::Path;

use brood_server::daemon::{self, RUN_DIR};
use brood_server::{BroodService, Identity, UNSET_VARIABLE, names_to_unset, serve};

/// The protocol version this binary speaks. The feature `protocol-mismatch` exists only so that
/// the integration tests can place a server that speaks another one
/// (API-server-outlives-its-tunnel §8).
const PROTOCOL_VERSION: u32 = if cfg!(feature = "protocol-mismatch") {
    brood_proto::PROTOCOL_VERSION + 1
} else {
    brood_proto::PROTOCOL_VERSION
};

fn main() -> std::process::ExitCode {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let result = match mode.as_str() {
        "relay" => user_dir().and_then(|dir| daemon::relay(&dir)),
        "stop" => user_dir().and_then(|dir| daemon::stop(&dir)).map(|_| ()),
        "serve" => {
            unset_variables();
            user_dir().and_then(|dir| runtime(true).block_on(daemon::run(&dir, service())))
        }
        "" => {
            unset_variables();
            runtime(false).block_on(serve_stdio())
        }
        other => Err(format!("unknown mode '{other}'; use serve, relay, or stop")),
    };
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("brood-server: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// The socket directory of this process's user, checked (API-server-outlives-its-tunnel §2).
fn user_dir() -> Result<std::path::PathBuf, String> {
    daemon::socket_dir(Path::new(RUN_DIR), rustix::process::getuid().as_raw())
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

/// A runtime on one thread with no timer. The standard streams are read on blocking threads; the
/// socket of `serve` needs the I/O driver. A runtime with all drivers, as #[tokio::main] builds
/// it, would also start the signal driver wherever another crate of the build enables tokio's
/// `signal` feature.
fn runtime(io: bool) -> tokio::runtime::Runtime {
    let mut builder = tokio::runtime::Builder::new_current_thread();
    if io {
        builder.enable_io();
    }
    builder.build().expect("a runtime starts")
}

async fn serve_stdio() -> Result<(), String> {
    let io = tokio::io::join(tokio::io::stdin(), tokio::io::stdout());
    serve(io, service()).await.map_err(|e| e.to_string())
}
