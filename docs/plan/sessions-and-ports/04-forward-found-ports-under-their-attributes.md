# Ticket: Forward the ports a Workspace opens, under portsAttributes

## What to build

The tracer bullet of API-ports-found-and-forwarded, for TCP.
- `brood-devcontainer` interprets `portsAttributes` and `otherPortsAttributes`, and the label
  records them.
- A call `WatchPorts` streams the TCP ports the container starts or stops listening on, read from
  `/proc/net/tcp{,6}`.
- The holder of `brood-client` serves each found port unless `onAutoForward` is `ignore`. It takes
  the next free host port where the same is taken, unless `requireLocalPort`. It closes a port no
  longer listened on.
- `brood forward` and `brood serve` show the label, the host port, and the protocol, and name a
  port found with `notify`.

## Acceptance criteria

- [ ] Given a definition with `portsAttributes` of `label`, `onAutoForward`, `requireLocalPort`,
  and `protocol`, then it starts. Given an unknown key, then it is refused by name.
- [ ] Given a running Workspace and `brood forward`, when a process starts listening on a TCP port,
  then the port is served on the host within two seconds, and a connection reaches it.
- [ ] Given `onAutoForward: ignore` for that port, then it is not served.
- [ ] Given a host port that is taken, then the next free one serves it and both are named; with
  `requireLocalPort`, none serves it and the port is named.
- [ ] Given the process stops listening, then the host port closes.
- [ ] API-ports-found-and-forwarded, which the maintainer accepted on 2026-12-06, is accepted and
  its predecessor superseded, with the citations moved.

## Read first

- Touches: `crates/brood-devcontainer/`, `crates/brood-proto/`,
  `crates/brood-server/src/forward.rs`,
  `crates/brood-client/src/forward.rs`, `crates/brood-core/`, `crates/brood-cli/src/main.rs`,
  `crates/brood-api/`, `docs/API.md`, `README.md`, `docs/ARCHITECTURE.md`
- API-ports-found-and-forwarded; API-devcontainer-json-subset-with-features §3, §6.
- G-20 of the specification.
- Seam: `crates/brood-client/tests/forward.rs`; the unit tests of `brood-devcontainer`.

## Blocked by

- None (can start immediately), once the plan has merged.

## Mode

with the human: it changes the protocol in `brood-proto`.
