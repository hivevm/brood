# Ticket: Forward UDP ports

## What to build

- A call `Datagrams` carries the datagrams of one UDP port both ways, each with the host's source.
- `WatchPorts` reports bound UDP ports from `/proc/net/udp{,6}`.
- The holder binds UDP on the host's `127.0.0.1`, and maps each host source to its answers.
- A port of `forwardPorts` is UDP where its `portsAttributes` names `"protocol": "udp"`.

## Acceptance criteria

- [ ] Given a UDP echo in the Workspace, when a host client sends a datagram to the forwarded
  port, then the echo's answer comes back to that client.
- [ ] Given two host clients at once, then each receives its own answers.
- [ ] Given a UDP port found by `WatchPorts`, then it is served as a TCP port found is.

## Read first

- Touches: `crates/brood-proto/`, `crates/brood-server/src/forward.rs`,
  `crates/brood-client/src/forward.rs`, `crates/brood-devcontainer/`, `docs/API.md`, `README.md`,
  `docs/ARCHITECTURE.md`
- API-ports-found-and-forwarded §3, §4, §7.
- G-20 of the specification.
- Seam: `crates/brood-client/tests/forward.rs`.

## Blocked by

- docs/plan/sessions-and-ports/04-forward-found-ports-under-their-attributes.md

## Mode

with the human: it changes the protocol in `brood-proto`.
