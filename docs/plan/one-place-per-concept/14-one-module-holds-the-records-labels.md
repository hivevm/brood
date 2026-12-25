# Ticket: one module writes and reads the labels of a Workspace's record

## What to build

As the ADR of ticket 06 decides. The label keys of `workspace.rs`, `logins.rs`, `display.rs`,
`git_config.rs`, `claude_data.rs`, `git.rs`, `features.rs`, and `ids.rs` move into one module,
with the writing half of `spec()` and every reader. `Kept` gains the app ports and the collector's
port. The list of Workspaces and `brood-api` read only through it, and the trust of an old
container's display has one rule. `kept` and `workspace` no longer depend on each other.

## Acceptance criteria

- [ ] Given the tests of the start, the rebuild, and the list, when the change lands, then they pass
      unchanged.
- [ ] Given the tree, when the test the ADR names runs, then no other module names a label's key.
- [ ] Given an old local folder's container without the label of a Git URL, when the list and a
      rebuild read its display, then both say the same, by a test.

## Read first

- Touches: `crates/brood-core/src/` (the modules named above), `crates/brood-api/src/lib.rs`,
  `crates/brood-api/src/containers.rs`
- The ADR of ticket 06; ARC-workspaces-recorded-as-container-labels

## Blocked by

- docs/plan/one-place-per-concept/06-propose-one-module-for-the-records-labels.md
- docs/plan/one-place-per-concept/07-one-place-for-a-workspaces-own-volume.md

## Mode

with the human: it moves the record every existing container carries.
