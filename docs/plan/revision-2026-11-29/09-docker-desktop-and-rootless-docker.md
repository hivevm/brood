# Ticket: Measure the host user's IDs under Docker Desktop for Linux and rootless Docker

## What to build

ARC-host-ids-under-every-engine measures rootful Docker, rootful Podman, and rootless Podman in CI,
and leaves two engines out of scope that a Linux user may run:

- Docker Desktop for Linux, which runs its engine in a virtual machine and shares host folders
  through its own file sharing. Brood takes it for rootful and changes the remote user's IDs; it
  is unmeasured whether host files show under the host user's UID there, and so whether the change
  helps or hurts;
- rootless Docker, which has no `keep-id`, so the remote user of a Workspace from a host folder
  writes nothing into it.

Found by the design revision of the spec nuc-definitions (its ticket 06, whose criterion on Docker
Desktop for Linux the CI could not meet).

## Acceptance criteria

- [ ] Given a host with Docker Desktop for Linux, when Q-4's checklist
  (`scripts/check-integration.sh --checklist`) runs against it, then the pull request records
  whether the remote user's IDs changed and the written file's owner on the host.
- [ ] Given a host with rootless Docker, when the checklist runs, then the pull request records the
  written file's owner on the host.
- [ ] Given a finding against ARC-host-ids-under-every-engine, when it is recorded, then a ticket
  or a `proposed` ADR follows from it.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/docker.rs`,
  `crates/brood-cli/tests/workspaces.rs`
- ARC-host-ids-under-every-engine, its clauses 1, 2, and 8.
- The checklist test in `crates/brood-cli/tests/workspaces.rs`:
  `a_derived_image_keeps_the_base_config_and_the_workspace_writes_as_the_host_user`.

## Blocked by

- None (can start immediately)

## Mode

with the human: it needs hosts with Docker Desktop for Linux and with rootless Docker, which
neither the Dev Container nor CI offers.
