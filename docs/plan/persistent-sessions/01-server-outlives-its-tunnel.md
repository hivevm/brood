# Ticket: The Brood Server outlives its Exec Tunnel, reached through a relay

## What to build

The tracer bullet. `brood ping` and every other command reach a Brood Server that keeps running
in the Workspace after `brood` ends. `brood-core` starts it by a detached exec where none
answers, and each Exec Tunnel runs the placed binary as a relay to its Unix socket. Terminals and
processes still end with their call; the next ticket makes them Sessions. A protocol mismatch
with a running server is named, and `brood restart-server [<name>]` replaces it.

## Acceptance criteria

- [ ] Given a running container without a Brood Server, when the user runs `brood ping` twice,
  then both report the same server process id, and the server still runs after each `brood`
  ended.
- [ ] Given a running Brood Server, when the test reads the container's socket tables, then it
  finds no TCP listener and one Unix listener, at `/run/brood/<uid>/server.sock`, whose directory
  belongs to the remote user with the mode `0700` (Q-5).
- [ ] Given a socket directory of another owner or mode, when the Brood Server starts, then it
  refuses to listen and says why.
- [ ] Given two clients that connect at the same moment to a container without a server, when
  both have finished, then exactly one Brood Server runs.
- [ ] Given a running server of another protocol version, when the user runs `brood ping`, then
  `brood` fails before any other call and names both versions, the number of Sessions, and
  `brood restart-server`.
- [ ] Given that mismatch, when the user runs `brood restart-server`, then the old server is gone,
  the new one answers, and `brood` named what it ended.
- [ ] Given the CLI and the UI connected at once, when each makes calls, then both are served
  (Q-3 for each tunnel).
- [ ] The integration test of the first criterion passes on Docker in the job `integration` and on
  rootless Podman in the Podman workflow.
- [ ] The tests that cited API-grpc-over-exec-tunnel cite API-server-outlives-its-tunnel once the
  maintainers accept it, by the steps of the skill `propose-adr` for a superseding ADR.

## Read first

- Touches: `crates/brood-server/`, `crates/brood-core/src/place.rs`,
  `crates/brood-core/src/docker.rs`, `crates/brood-core/src/lib.rs`, `crates/brood-client/`,
  `crates/brood-proto/`, `crates/brood-cli/`, `crates/brood-cli/tests/exec_tunnel.rs`,
  `docs/ARCHITECTURE.md`, `docs/API.md`, `README.md`
- API-server-outlives-its-tunnel, all of it; SEC-brood-places-its-server.
- Q-1, Q-2, Q-3, Q-5 and G-2 of the specification. Glossary: Brood Server, Exec Tunnel,
  Handshake.
- *How it runs*, `brood ping`, in `docs/ARCHITECTURE.md`: the path this ticket rebuilds.
- Seam: the Handshake test pattern for the server's listener, fed a duplex stream in place of the
  socket; an `#[ignore]` integration test in `crates/brood-cli/tests/` for the engine.

## Blocked by

- None (can start immediately), once the plan has merged.

## Mode

with the human: it changes the Exec Tunnel, the placement of the Brood Server, and the protocol,
which OPS-agents-work-tickets-in-parallel never works unattended. Podman's handling of a detached
exec is unverified until this ticket's test runs there.
