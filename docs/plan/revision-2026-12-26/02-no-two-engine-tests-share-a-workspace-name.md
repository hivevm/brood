# Ticket: a check that no two engine tests share a Workspace's name

## What to build

The engine tests name their Workspaces and scratch folders by hand, as
`format!("brood-cl-{case}-{}", std::process::id())` and the like. All tests of one binary share
the process id, so two tests whose prefixes meet share a name. `crates/brood-cli/tests/claude.rs`
alone holds more than twenty such names, and `Scratch::new` builds its folder by the same pattern.
CI runs the engine tests in parallel against one engine, so two tests that share a name remove or
start each other's container.

A check refuses that. One helper of each test crate names a Workspace and a scratch folder from
the test's own name and the process id. A structural test finds no `std::process::id()` in a name
of an engine test that does not go through it. Where the helper cannot be had, a table of the
prefixes, which the check holds unique, does the same.

Evidence: CI run 51923772429 of package A of one-place-per-concept failed its integration job.
The new test of ticket 21 named its Workspace `brood-cl-first-<pid>`, the name one of
`every_workspace_gets_claude_code_from_the_hosts_one_copy_which_none_can_reach` gives. It cost a
red run of CI and a rename to `brood-cl-up-*` (ticket 21's hand-off, *Checks*). No convention names
it: *A name unique per run comes from `mktemp`* covers a script's process id, and ticket 07 of
revision-2026-12-25 proposes to drop it.

## Acceptance criteria

- [ ] Given two engine tests of one crate, when each names a Workspace through the helper, then
      the names differ, by a unit test of the helper.
- [ ] Given a test that builds a name from `std::process::id()` without the helper, when the
      structural test reads the engine tests of `brood-cli` and `brood-api`, then it fails and
      names the test.
- [ ] Given the engine tests after the change, when CI runs them, then each passes as before.

## Read first

- Touches: `crates/brood-cli/tests/claude.rs`, `crates/brood-cli/tests/workspaces.rs`,
  `crates/brood-cli/tests/git_sources.rs`, `crates/brood-api/tests/engine.rs`
- `docs/CONVENTIONS.md`, the entries *Engine tests share one engine* and *A name unique per run
  comes from `mktemp`*; ticket 07 of revision-2026-12-25

## Blocked by

- None (can start immediately)

## Mode

with the human: the human decides it together with ticket 07 of revision-2026-12-25, which drops
the convention closest to it, and whether the check is a structural test or a convention.
