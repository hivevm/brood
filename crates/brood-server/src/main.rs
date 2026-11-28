//! `brood-server`: serves the Brood protocol on standard input and output, one connection, and
//! exits when the client closes it. Logs go to standard error only (API-grpc-over-exec-tunnel §1).

use brood_server::{BroodService, Identity, serve};

/// The protocol version this binary speaks. The feature `protocol-mismatch` exists only so that
/// the integration tests can place a server that speaks another one (API-grpc-over-exec-tunnel §5).
const PROTOCOL_VERSION: u32 = if cfg!(feature = "protocol-mismatch") {
    brood_proto::PROTOCOL_VERSION + 1
} else {
    brood_proto::PROTOCOL_VERSION
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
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
