# Ticket: brood ping reaches a Brood Server through the Exec Tunnel

## What to build

The tracer bullet. `brood ping <container>` finds a running container, uploads the matching Brood
Server binary to `/opt/brood/<version>/`, starts it by an exec, runs the Handshake over gRPC on
the exec's streams, and prints the server version, operating system, and user.

- A Cargo workspace with the crates `brood-proto`, `brood-server`, `brood-core`, `brood-client`,
  and `brood-cli`, one pinned toolchain, and one lockfile.
- `brood-proto`: a service with `Ping` and `Hello`. `Hello` returns the protocol version, the
  server version, the operating system, and the user.
- `brood-server`: a static binary for musl on x86_64 and aarch64 that serves gRPC on its standard
  streams.
- `brood-core`: finds the container, uploads the binary through the Docker Backend, starts it,
  and returns a bidirectional stream.
- `brood-client`: a tonic client over that stream, with the Handshake and a clear error on a
  version mismatch.
- `brood-cli`: `brood ping <container>`.

## Acceptance criteria

- [ ] Given a running Dev Container, such as one from the NUC template, when `brood ping` runs,
  then the server version and the user appear in under 2 seconds.
- [ ] Given a Brood Server with another protocol version, when the client connects, then it
  aborts with a message that names both versions.
- [ ] Given a running container, when one tunnel carries 1,000 sequential `Ping` calls, then none
  fails.
- [ ] Given the Brood Server binary, when it runs in an image built from `scratch`, then it answers
  the Handshake.
- [ ] Given a container started from a plain image without NUC, when `brood ping` runs, then it
  prints the same three values (G-11).
- [ ] Given a container Brood pinged, when its mounts and environment are inspected, then it holds
  no daemon socket and no daemon address (Q-1).
- [ ] Given a running Brood Server, when the sockets of its process are listed, then it listens on
  none (Q-5).
- [ ] Given a dependency edge between the crates outside ARC-crates-depend-toward-proto, when the
  unit tests run, then the structural test fails.
- [ ] Given the pull request of this ticket, when the maintainer reads it, then it names what was
  checked on macOS, Podman, and Kiri, and what is open.

Tested by: an integration test in the job `integration`, against the runner's Docker, for every
criterion about a container.

## Read first

- Touches: `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`, `crates/`, `scripts/build-server.sh`,
  `docs/ARCHITECTURE.md`, `docs/CONVENTIONS.md`, `CONTRIBUTING.md`, `README.md`
- Glossary: Brood Server, Exec Tunnel, Handshake, Backend.
- The ADRs API-grpc-over-exec-tunnel, SEC-brood-places-its-server, ARC-crates-depend-toward-proto,
  ARC-backends-behind-one-trait, OPS-server-linked-static-musl, OPS-server-binaries-beside-brood,
  OPS-protos-compiled-without-protoc.
- This ticket lays the golden path and the test pattern; it names both in `docs/ARCHITECTURE.md`.

## Blocked by

- None (can start immediately)

## Mode

with the human: it lays the Exec Tunnel, the placement of the Brood Server, and the protocol,
which OPS-agents-work-tickets-in-parallel never works unattended.
