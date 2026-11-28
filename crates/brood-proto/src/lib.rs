//! The gRPC protocol between `brood` and the Brood Server (API-grpc-over-exec-tunnel).

/// The version of the protocol. The Handshake compares it, and a change that breaks a call an
/// older peer makes raises it (API-grpc-over-exec-tunnel §6).
pub const PROTOCOL_VERSION: u32 = 1;

/// The generated messages, client, and server of `brood.v1`.
pub mod v1 {
    tonic::include_proto!("brood.v1");
}
