//! `brood-server`: serves the Brood protocol on standard input and output, one connection, and
//! exits when the client closes it. Logs go to standard error only (API-grpc-over-exec-tunnel §1).

use brood_server::{BroodService, Identity, UNSET_VARIABLE, names_to_unset, serve};

/// The protocol version this binary speaks. The feature `protocol-mismatch` exists only so that
/// the integration tests can place a server that speaks another one (API-grpc-over-exec-tunnel §5).
const PROTOCOL_VERSION: u32 = if cfg!(feature = "protocol-mismatch") {
    brood_proto::PROTOCOL_VERSION + 1
} else {
    brood_proto::PROTOCOL_VERSION
};

fn main() -> std::process::ExitCode {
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
    // A runtime without drivers: the server reads its standard streams on blocking threads and
    // needs no timer. A runtime with all drivers, as #[tokio::main] builds it, would start the
    // signal driver and open a socket pair wherever another crate of the build enables tokio's
    // `signal` feature (API-grpc-over-exec-tunnel §2).
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime without drivers starts");
    runtime.block_on(run())
}

async fn run() -> std::process::ExitCode {
    let io = tokio::io::join(tokio::io::stdin(), tokio::io::stdout());
    let service = BroodService::new(PROTOCOL_VERSION, Identity::of_this_process());
    match serve(io, service).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("brood-server: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
