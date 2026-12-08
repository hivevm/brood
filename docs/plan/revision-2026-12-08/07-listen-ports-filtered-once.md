# Ticket: The Brood Server's own listeners are passed by in one place

## What to build

The ports of `Listen` are kept from being forwarded back twice: `WatchPorts` passes them by in
`crates/brood-server/src/ports.rs`, and the daemon's rule in `crates/brood-api/src/lib.rs` also
sets them to `ignore`. Both came in 6ae89bc for the #48 must-fix "the server's own listener found
and forwarded back". SEC-host-ports-reachable-from-workspace §1 puts the rule in `WatchPorts`.
The daemon's copy also hides a port of the Workspace's own at that number where `Listen` failed.

The daemon's copy goes, or the case it still covers is named in a test.

## Acceptance criteria

- [ ] Given a Workspace that reaches a host port, when `WatchPorts` runs, then the server's listener
  is not reported; a test of `brood-server` decides it.
- [ ] Given a `Listen` that failed and a process of the Workspace listening at that port, when the
  daemon holds the Workspace, then that port is forwarded.

## Read first

- Touches: `crates/brood-server/src/ports.rs`, `crates/brood-api/src/lib.rs`
- SEC-host-ports-reachable-from-workspace, API-forwards-held-by-daemon.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- Decided by test: the two criteria.
- Isolated: the found-port rule of the daemon; a wrong result costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red test or engine test; the second criterion proves it right.
- Stop: after three attempts at a criterion that stays red, the session leaves its state here and
  hands off.
