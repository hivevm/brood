# Ticket: the ports a definition forwards reach the host's loopback address

## What to build

A port the definition lists in `forwardPorts` is served on the host's `127.0.0.1` and carried
through the Exec Tunnel to the same port inside the container. The Brood Server connects to it and
listens on none. `brood ls` or the web UI shows each forward and its host port.

A proposed ADR decides the call that carries a connection, the protocol version it raises, and
which process holds the forwards: `brood serve`, a `brood forward` that runs in the foreground, or
both.

## Acceptance criteria

- [ ] Given a Workspace whose definition forwards port 8000 and a server listening there inside the
  container, when the user opens `http://127.0.0.1:8000` on the host, then the server answers.
- [ ] Given that forward, when the Workspace stops, then the host port is released.
- [ ] Given a host port that is taken, when the forward starts, then Brood names the port and
  forwards nothing silently elsewhere.
- [ ] Given the Brood Server, when its sockets are listed, then it listens on no port.

Tested by: an in-process test of the call against a Brood Server and a local server; an integration
test on the runner's Docker with a small HTTP server in the container.

## Read first

- Touches: `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`,
  `crates/brood-cli/`, `crates/brood-api/`
- The spec `docs/plan/nuc-definitions/spec.md`.
- The ADR API-grpc-over-exec-tunnel, its clauses 2 and 6.
- The golden path of a call in `docs/ARCHITECTURE.md`.

## Blocked by

- None (can start immediately)

## Mode

with the human: it opens ports on the host and changes the protocol.
