# Ticket: An engine test finds the folder of an old Brood Server removed

## What to build

The spec sessions-and-ports named an engine test of the pruning of an old folder (G-22). None
landed: `brood-server prune` is tested by unit tests of its folders in
`crates/brood-server/src/daemon.rs` and of its call over a fake Backend in
`crates/brood-core/src/place.rs`. No test runs it as root through a real engine, reads `/proc`
of a real container, or sees what a rootless engine does with it.

An engine test under `crates/brood-cli/tests/` places a folder `/opt/brood/<version>-<digest>/`
of another build in a Workspace, opens a tunnel that places or starts the server, and finds the
old folder gone and its own kept.

The prune keeps a folder whose binary changed in the last ten minutes, by its change time, which
a test cannot set back. The test therefore needs a seam, such as a grace the test can set to
zero; choosing it is part of this ticket.

## Acceptance criteria

- [ ] Given a running Workspace with an old folder under `/opt/brood/` that no process runs from
  and that is older than the grace, when a tunnel places or starts the Brood Server, then the
  folder is gone and the folder of the running server stays.
- [ ] Given the same old folder within the grace, then it stays.
- [ ] The test is `#[ignore]`, runs through `scripts/check-integration.sh`, and cites G-22 with a
  `Verifies:` marker.

## Read first

- Touches: `crates/brood-cli/tests/workspaces.rs`, `crates/brood-server/src/main.rs`,
  `crates/brood-server/src/daemon.rs`, `crates/brood-core/src/place.rs`
- SEC-server-placed-by-digest; API-server-relay-and-stop-byte; G-22 of the specification.
- CONVENTIONS: an integration test reads a terminal as a terminal.
- Seam: the engine tests of `crates/brood-cli/tests/workspaces.rs`.

## Blocked by

- None (can start immediately)

## Mode

with the human: the seam for the grace widens what the Brood Server's binary takes, and the human
decides its shape, an argument or a variable of the test. The Dev Container has no engine, so only
CI decides the test.
