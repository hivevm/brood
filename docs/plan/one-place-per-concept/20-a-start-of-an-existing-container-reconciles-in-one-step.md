# Ticket: a start of an existing container reconciles in one step, from a final plan

## What to build

`bring_up` of `workspace.rs` (about 385 lines) keeps six mutable values (`logins`, `git`,
`git_bound`, `remade`, `has_display`, `claude_phases`) and changes the plan after planning: the
layout of Claude Code's data is set inside it. Fixes of orders of steps inside it: 815c673a,
92b058a1, b21930f7, and 5eddd370.

The layout of Claude Code's data moves into planning, so that `bring_up` takes the plan unchanged.
One function reconciles an existing container with the plan and returns what it keeps: its logins,
its git, the bind of git's old copy (SEC-git-config-in-a-volume §17), whether it was made anew,
and its display. `bring_up` calls it and passes its result on. Behaviour stays as it is, and
`docs/ARCHITECTURE.md` names the step.

## Acceptance criteria

- [ ] Given the tests of `brood-core`, `brood-api`, and `brood-cli`, when the change lands, then
      they pass unchanged.
- [ ] Given `bring_up`, when the change lands, then it takes the plan by shared reference, so that
      the compiler decides that a start does not change it.
- [ ] Given an existing container of each source, when a start reconciles it, then the
      reconciling function's result is tested at its own seam.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/rebuild.rs`,
  `crates/brood-core/src/claude_data.rs`
- ARC-start-steps-in-one-place, OPS-claude-data-kept-per-workspace, SEC-git-config-in-a-volume,
  SEC-logins-host-or-none

## Blocked by

- docs/plan/one-place-per-concept/13-the-rules-of-a-mount-from-the-host-run-in-one-place.md
- docs/plan/one-place-per-concept/14-one-module-holds-the-records-labels.md
- docs/plan/one-place-per-concept/19-a-new-containers-creation-is-four-named-steps.md

## Mode

with the human: the order of a start is where its fixes were, and a move that keeps every test
green may still change an order no test pins.
