# Ticket: A brood daemon keeps the forwards while brood is gone

## What to build

`brood daemon` follows ARC-host-daemon-holds-forwards.
- It has a socket and a lock in `$XDG_RUNTIME_DIR/brood/`, or in `/tmp/brood-<uid>/`.
- It finds the running Workspaces every few seconds, and holds their forwards through the holder
  of `brood-client`.
- `brood up` and `brood forward` start it where none answers.
- `brood daemon status` lists its forwards, and `brood daemon stop` ends it.
- `brood serve` shows the daemon's forwards where one runs.

## Acceptance criteria

- [ ] Given no daemon, when the user runs `brood up` on a definition with `forwardPorts`, then a
  daemon runs after `brood up` ended, and the port is served.
- [ ] Given two starts at once, then one daemon runs.
- [ ] Given a socket directory of another owner or mode, then the daemon refuses it and names why.
- [ ] Given a running daemon, `brood daemon status` lists each Workspace's forwards, and
  `brood daemon stop` ends it and closes them.
- [ ] Given a Workspace that stops, then the daemon closes its host ports.
- [ ] ARC-host-daemon-holds-forwards, which the maintainer accepted on 2026-12-06, is accepted.

## Read first

- Touches: `crates/brood-cli/`, `crates/brood-client/src/forward.rs`, `crates/brood-api/`,
  `docs/ARCHITECTURE.md`, `README.md`, `docs/API.md`
- ARC-host-daemon-holds-forwards; API-ports-found-and-forwarded §8.
- G-21 of the specification.
- Seam: tests of the daemon's socket and lock as `crates/brood-server/tests/daemon.rs` tests the
  server's; a fake Backend for the Workspaces.

## Blocked by

- docs/plan/sessions-and-ports/04-forward-found-ports-under-their-attributes.md

## Mode

with the human: a process of Brood that outlives its command on the host is new ground, and its
security is the maintainer's to judge.
