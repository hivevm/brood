# API-grpc-over-exec-tunnel: Client and Brood Server speak gRPC over the Exec Tunnel, opened by a Handshake

- **Status:** ⚪ superseded by [API-server-outlives-its-tunnel](API-server-outlives-its-tunnel.md)
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`

## Context

The client drives terminals, files, processes, and agents in a Workspace (G-6 to G-8). A
Workspace has no host daemon in reach
([NUC-container-hides-host-daemon §2](NUC-container-hides-host-daemon.md)), and the Brood Server
opens no network port (Q-5). One channel always exists between host and container: an exec with
attached standard streams, which every engine with a Docker-compatible API offers.

gRPC brings typed services, streaming in both directions, and code generation for Rust through
tonic and prost. It runs over any ordered byte stream that carries HTTP/2. A version mismatch
between client and server is the failure every long-lived Workspace meets, so it has to be named
before any other call (G-2).

## Decision

We will connect client and Brood Server by gRPC on the standard streams of one exec, opened by a
Handshake.

1. **Transport.** The Brood Server must serve gRPC on its standard input and output, as one HTTP/2
   connection. It must write logs only to standard error.
2. **No port, no socket.** The Brood Server must not listen on a network port or a Unix socket. No
   Workspace may receive the host's container daemon socket for Brood's sake.
3. **Library.** The services must be defined in Protocol Buffers in `brood-proto` and implemented
   with `tonic`.
4. **Handshake.** The first call on a new Exec Tunnel must be `Hello`. The server answers with its
   protocol version, its own version, its operating system, and its user.
5. **Mismatch.** When the protocol version differs from the client's, the client must close the
   tunnel before any other call. Its error must name both versions and what to do.
6. **Protocol version.** The protocol version is one integer in `brood-proto`. A change must raise
   it when it breaks a call an older peer makes.

**Out of scope:** the services beyond `Ping` and `Hello`; several Exec Tunnels per Workspace;
compression and keep-alive settings, which the robustness test of Q-3 settles.

## Latitude

None.

## Alternatives considered

- **A TCP port forwarded into the container** — opens a port in every Workspace, which Q-5 rules
  out.
- **A Unix socket in a shared volume** — needs a mount in the Workspace's definition, which
  [SEC-brood-places-its-server](SEC-brood-places-its-server.md) rules out.
- **JSON-RPC over the standard streams**, as LSP does — no streaming types and no generated client.
  Terminals and file transfer need both.
- **One exec per call** — pays the exec's start for every call, which fails Q-2 for an interactive
  terminal.

## Sources / Prior art

- gRPC over HTTP/2 — <https://github.com/grpc/grpc/blob/master/doc/PROTOCOL-HTTP2.md>.
- tonic — <https://github.com/hyperium/tonic>, release 0.14.9 on crates.io, read on 2026-11-28.
- Docker Engine API, *Start an exec instance* with attached streams —
  <https://docs.docker.com/reference/api/engine/version/v1.47/#tag/Exec/operation/ExecStart>.
- VS Code Remote and the Language Server Protocol, which run their protocols over the standard
  streams of a child process — <https://microsoft.github.io/language-server-protocol/>.

## Consequences

- Positive: one channel serves every engine with a Docker-compatible API, and later Kubernetes
  through its exec.
- Negative / trade-offs: the engine multiplexes standard output and standard error on one
  stream, which the client has to separate. A broken exec drops every call in flight.
- Follow-ups: reconnecting after a dropped tunnel.

## Enforcement

The integration test of the first ticket opens an Exec Tunnel to a real container. It checks the
Handshake and its mismatch, and cites this ADR with a `Verifies:` marker. A test of `brood-server`
starts the binary and finds no listening socket of its process.
