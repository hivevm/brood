//! The protocol is compiled by protox, and the generated service is the one the proto file names.
//!
//! Verifies: OPS-protos-compiled-without-protoc

use brood_proto::v1::brood_server::{Brood, BroodServer};
use brood_proto::v1::{
    HelloReply, HelloRequest, PingReply, PingRequest, TerminalInput, TerminalOutput,
};
use tonic::codegen::tokio_stream::{self, Empty};
use tonic::server::NamedService;
use tonic::{Request, Response, Status, Streaming};

/// A service that implements every call; it compiles only while the generated trait has them.
struct Every;

#[tonic::async_trait]
impl Brood for Every {
    async fn hello(&self, _: Request<HelloRequest>) -> Result<Response<HelloReply>, Status> {
        Err(Status::unimplemented("hello"))
    }

    async fn ping(&self, request: Request<PingRequest>) -> Result<Response<PingReply>, Status> {
        Ok(Response::new(PingReply {
            sequence: request.into_inner().sequence,
        }))
    }

    type TerminalStream = Empty<Result<TerminalOutput, Status>>;

    async fn terminal(
        &self,
        _: Request<Streaming<TerminalInput>>,
    ) -> Result<Response<Self::TerminalStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }
}

#[test]
fn the_generated_service_is_brood_v1_brood() {
    assert_eq!(<BroodServer<Every> as NamedService>::NAME, "brood.v1.Brood");
}

#[test]
fn the_handshake_messages_carry_their_fields() {
    let request = HelloRequest {
        protocol_version: brood_proto::PROTOCOL_VERSION,
        client_version: "0.1.0".into(),
    };
    let reply = HelloReply {
        protocol_version: request.protocol_version,
        server_version: "0.1.0".into(),
        os: "Debian".into(),
        user: "vscode".into(),
    };
    assert_eq!(reply.protocol_version, 1);
}

#[test]
fn the_build_script_compiles_with_protox_and_never_calls_protoc() {
    let script = include_str!("../build.rs");
    assert!(script.contains("protox::compile"), "{script}");
    assert!(!script.contains("PROTOC"), "{script}");
    assert!(!script.contains("compile_protos"), "{script}");
}
