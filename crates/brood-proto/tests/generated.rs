//! The protocol is compiled by protox, and the generated service is the one the proto file names.
//!
//! Verifies: OPS-rust-workspace-checks-declared

use brood_proto::v1::brood_server::{Brood, BroodServer};
use brood_proto::v1::{
    AcceptInput, ConnectInput, ConnectOutput, Datagram, DatagramInput, FileChunk, HelloReply,
    HelloRequest, KillSessionReply, KillSessionRequest, ListDirReply, ListDirRequest,
    ListSessionsReply, ListSessionsRequest, ListenEvent, ListenRequest, PingReply, PingRequest,
    PortEvent, ProcessInput, ProcessOutput, ReadFileRequest, TerminalInput, TerminalOutput,
    WatchPortsRequest, WriteFileInput, WriteFileReply,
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

    async fn kill_session(
        &self,
        _: Request<KillSessionRequest>,
    ) -> Result<Response<KillSessionReply>, Status> {
        Ok(Response::new(KillSessionReply {}))
    }

    async fn list_sessions(
        &self,
        _: Request<ListSessionsRequest>,
    ) -> Result<Response<ListSessionsReply>, Status> {
        Ok(Response::new(ListSessionsReply::default()))
    }

    type TerminalStream = Empty<Result<TerminalOutput, Status>>;

    async fn terminal(
        &self,
        _: Request<Streaming<TerminalInput>>,
    ) -> Result<Response<Self::TerminalStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }

    type ReadFileStream = Empty<Result<FileChunk, Status>>;

    async fn read_file(
        &self,
        _: Request<ReadFileRequest>,
    ) -> Result<Response<Self::ReadFileStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }

    type ShowFileStream = Empty<Result<FileChunk, Status>>;

    async fn show_file(
        &self,
        _: Request<ReadFileRequest>,
    ) -> Result<Response<Self::ShowFileStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }

    async fn write_file(
        &self,
        _: Request<Streaming<WriteFileInput>>,
    ) -> Result<Response<WriteFileReply>, Status> {
        Err(Status::unimplemented("write_file"))
    }

    async fn list_dir(&self, _: Request<ListDirRequest>) -> Result<Response<ListDirReply>, Status> {
        Err(Status::unimplemented("list_dir"))
    }

    type RunStream = Empty<Result<ProcessOutput, Status>>;

    async fn run(
        &self,
        _: Request<Streaming<ProcessInput>>,
    ) -> Result<Response<Self::RunStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }

    type ConnectStream = Empty<Result<ConnectOutput, Status>>;

    async fn connect(
        &self,
        _: Request<Streaming<ConnectInput>>,
    ) -> Result<Response<Self::ConnectStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }

    type DatagramsStream = Empty<Result<Datagram, Status>>;

    async fn datagrams(
        &self,
        _: Request<Streaming<DatagramInput>>,
    ) -> Result<Response<Self::DatagramsStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }

    type WatchPortsStream = Empty<Result<PortEvent, Status>>;

    async fn watch_ports(
        &self,
        _: Request<WatchPortsRequest>,
    ) -> Result<Response<Self::WatchPortsStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }

    type ListenStream = Empty<Result<ListenEvent, Status>>;

    async fn listen(
        &self,
        _: Request<ListenRequest>,
    ) -> Result<Response<Self::ListenStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }

    type AcceptStream = Empty<Result<ConnectOutput, Status>>;

    async fn accept(
        &self,
        _: Request<Streaming<AcceptInput>>,
    ) -> Result<Response<Self::AcceptStream>, Status> {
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
        pid: 42,
        sessions: 3,
    };
    assert_eq!(reply.protocol_version, brood_proto::PROTOCOL_VERSION);
    assert_eq!((reply.pid, reply.sessions), (42, 3));
}

#[test]
fn the_build_script_compiles_with_protox_and_never_calls_protoc() {
    let script = include_str!("../build.rs");
    assert!(script.contains("protox::compile"), "{script}");
    assert!(!script.contains("PROTOC"), "{script}");
    assert!(!script.contains("compile_protos"), "{script}");
}
