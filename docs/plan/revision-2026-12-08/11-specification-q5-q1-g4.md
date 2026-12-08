# Ticket: Accept or reject the change of Q-5, Q-1, and G-4

## What to build

Three criteria of the specification did not say what the system does. The branch of the design
revision of 2026-12-08 restates them in `docs(spec):` commits of their own:

- **Q-5**: the Brood Server listens on one Unix socket in a directory only its user enters, and
  on a port of the container's loopback only while a client's `Listen` names it. Its test runs
  without `Listen`. The threat on the Brood Server's ports names the same ports.
- **Q-1**: no container mounts the daemon's socket or carries its address. No host port a
  Workspace reaches answers as the daemon's API over plain HTTP when Brood joins a connection to
  it. A daemon that answers only over TLS is outside the goal. Its measure names the test in
  `crates/brood-client/tests/forward.rs`.
- **G-4**: a Git URL is cloned into the volume `dc-projects`, or into a host folder the user
  names.

The specification is the human's (NUC-documents-are-fixed §2). What is left is the maintainer's
decision on each commit.

## Acceptance criteria

- [ ] Given each `docs(spec):` commit of the branch, when the maintainer decides it, then an
  accepted one stands in `docs/SPECIFICATION.md`, and a rejected one is reverted.
- [ ] Given an accepted Q-5 or Q-1, then the ADR that decides it is accepted with it
  (docs/plan/revision-2026-12-08/08-ports-between-host-and-workspace-adr.md), and its markers
  move by its map.
- [ ] Given the decisions, then `scripts/check-all.sh` passes.

## Read first

- Touches: `docs/SPECIFICATION.md`
- Q-1, Q-5, G-4, and the threats of the specification; SEC-host-ports-refuse-the-engine,
  API-server-relay-and-listen-ports.

## Blocked by

- None (can start immediately)

## Mode

with the human: the specification is the human's, and Q-1 is a security goal.
