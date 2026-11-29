# Ticket: Take the measure of Q-4 for derived images and the host user's IDs on Podman

## What to build

Q-4 asks that `brood` work with Docker and Podman, measured by the CI matrix and, where CI cannot
reach, a checklist in the pull request. The tickets of the spec nuc-definitions ran on the runner's
Docker alone, and their hand-offs left unconfirmed:

- whether Podman's compatible `/commit` keeps the body, so that a derived image keeps the base's
  entrypoint, command, and environment, as the consequences of ARC-features-fetched-and-committed
  claim;
- what a Workspace from a host folder under rootless Podman can write into that folder, which
  ARC-remote-user-takes-host-ids leaves out of scope;
- whether Docker Desktop for Linux shows host files under the host's UID.

## Acceptance criteria

- [ ] Given a host with rootful and with rootless Podman, when `brood up` starts a definition with
  a Feature and `containerEnv`, then the checklist records the derived image's entrypoint,
  command, and environment, and whether the Workspace starts.
- [ ] Given the same hosts, when a Workspace from a host folder writes a file, then the checklist
  records the file's owner on the host.
- [ ] Given a host with Docker Desktop for Linux, when a Workspace from a host folder writes a
  file, then the checklist records whether the remote user's IDs changed and the file's owner on
  the host.
- [ ] Given a finding against an ADR, when it is recorded, then a ticket or a `proposed` ADR
  follows from it.

## Read first

- Touches: `crates/brood-core/src/docker.rs`, `crates/brood-core/src/features.rs`,
  `crates/brood-core/src/ids.rs`
- Q-4 of the specification; ARC-features-fetched-and-committed; ARC-remote-user-takes-host-ids.

## Blocked by

- None (can start immediately)

## Mode

with the human: it needs hosts with Podman that neither the Dev Container nor CI offers.
