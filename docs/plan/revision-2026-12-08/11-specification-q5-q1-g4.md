# Ticket: Draft the change of Q-5, Q-1, and G-4 with the human

## What to build

Three criteria no longer say what the system does:

- **Q-5** says the Brood Server has no network port and listens only on its Unix socket. Since
  SEC-host-ports-reachable-from-workspace it listens on the container's loopback for each
  `Listen`. Its test (`crates/brood-cli/tests/exec_tunnel.rs`) passes because no `Listen` runs.
  Draft: "the Brood Server … listens on one Unix socket in a directory only its user enters, and
  on a port of the container's loopback only while a client's `Listen` names it; measured by a
  test that, without `Listen`, finds no other listener." It moves API-forwards-held-by-daemon §4
  (ticket 08) and the convention on the server's drivers.
- **Q-1** says a Workspace never reaches the host's container daemon, measured by the absence of
  the socket. `hostPorts` or `--host-port` can name an engine that listens on TCP on the host's
  loopback, such as 2375, and nothing refuses it. Draft: "… no container Brood starts mounts its
  socket or carries its address, and no host port it reaches is one the engine listens on." It
  needs a refusal SEC-host-ports-reachable-from-workspace does not decide today: a superseding
  ADR.
- **G-4** says a Git URL is cloned into `dc-projects`; `--into` clones into a host folder the user
  names (`crates/brood-cli/tests/git_sources.rs`). Draft: "… into a subfolder of the volume
  `dc-projects`, or of a host folder the user names, …".

The specification is the human's (NUC-documents-are-fixed §2). The session drafts the text and
the ADRs it moves; the human lands it.

## Acceptance criteria

- [ ] Given the drafts, when the human decides each, then the accepted ones stand in
  `docs/SPECIFICATION.md`, and `scripts/check-all.sh` passes.
- [ ] Given an accepted Q-1, then an ADR decides the refusal and a test of it cites Q-1.

## Read first

- Touches: `docs/SPECIFICATION.md`, `docs/adr/`
- Q-1, Q-5, G-4; SEC-host-ports-reachable-from-workspace, API-forwards-held-by-daemon.

## Blocked by

- docs/plan/revision-2026-12-08/08-ports-between-host-and-workspace-adr.md, for Q-5

## Mode

with the human: the specification is the human's, and the Q-1 refusal is a security decision.
