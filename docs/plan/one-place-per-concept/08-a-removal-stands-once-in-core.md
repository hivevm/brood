# Ticket: a removal of a Workspace, and of its data, stands once in brood-core

## What to build

`brood rm` and the API's removal each chain the removal themselves: the container, git's volume,
the folder of Claude Code's data, and its volume. `brood claude-data rm` and the API's removal of
data each do the same, and the guard of running Sessions before a Workspace ends is written twice
(`agreed` of the CLI, `may_end` of the API). The copies differ already in how a failed removal of
data answers and where the settings file is found.

`brood-core` holds one removal of a Workspace with its data, one removal of data, and one guard,
as the ADR of ticket 04 decides. The CLI and the API call them and keep their output. Each drift is
settled as that ADR says.

Evidence: bf6426ff fixed the removal of a volume by its label in both callers and in core at once;
0a307165 touched the guard on both sides.

## Acceptance criteria

- [ ] Given the removal tests of the CLI and of the API, when the change lands, then they pass
      unchanged, or each test changed names the drift the ADR settles.
- [ ] Given a removal by either UI, when its data cannot be removed, then both answer as the ADR
      says, by a test of each.
- [ ] Given the CLI and the API, when the change lands, then neither calls the removal of a volume
      or of data of `brood-core` but through the one removal.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/git_config.rs`,
  `crates/brood-core/src/claude_data.rs`, `crates/brood-cli/src/main.rs`,
  `crates/brood-api/src/lib.rs`, `crates/brood-api/src/claude_data.rs`
- The ADR of ticket 04; SEC-git-config-in-a-volume, OPS-claude-data-kept-per-workspace; the
  golden path `after_start` of ARC-start-steps-in-one-place

## Blocked by

- docs/plan/one-place-per-concept/04-propose-the-steps-before-a-start-and-of-a-removal-in-core.md
- docs/plan/one-place-per-concept/07-one-place-for-a-workspaces-own-volume.md

## Mode

with the human: it settles drifts that a user of one UI meets.
