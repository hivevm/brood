//! The gRPC protocol between `brood` and the Brood Server (API-server-relay-and-listen-ports).

/// The version of the protocol. The Handshake compares it, and a change that breaks a call an
/// older peer makes raises it (API-server-relay-and-listen-ports §10).
pub const PROTOCOL_VERSION: u32 = 6;

/// The message of the FAILED_PRECONDITION with which the server refuses a reattach that
/// `reclaim`s, where a client of another identity writes (API-sessions-resume-where-stopped §9).
pub const TAKEN: &str = "another client writes to this Session";

/// The generated messages, client, and server of `brood.v1`.
pub mod v1 {
    tonic::include_proto!("brood.v1");
}
