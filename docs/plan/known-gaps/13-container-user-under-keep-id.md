# Ticket: A container under keep-id runs as the user it would run as elsewhere

## What to build

Under rootless Podman with `keep-id`, a container whose definition and image name no user runs as
the host user's UID, which the remote user holds, where it would run as root elsewhere. Brood's own
execs name their user, so nothing of Brood breaks, but a process that expects root as the
container's user does. Whether Brood names the container's user explicitly under `keep-id` is a
decision.

Found in the review of the ticket work of the design revision (#23); ARC-host-ids-under-every-engine
names it under its consequences.

## Acceptance criteria

- [ ] Given the maintainer's decision, when it is recorded, then a `proposed` ADR states it, or this
  ticket closes with the reason the default stays.
- [ ] Given the decision taken, when the checklist runs on rootless Podman, then it records the
  container's user.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-cli/tests/workspaces.rs`
- ARC-host-ids-under-every-engine §2.

## Blocked by

- None (can start immediately)

## Mode

with the human: it changes what an unset `containerUser` means under one engine, a decision an ADR
records.
