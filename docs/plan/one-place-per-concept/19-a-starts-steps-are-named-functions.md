# Ticket: a start's steps are named functions that each return what the next needs

## What to build

`bring_up` (about 385 lines) keeps six mutable values and changes the plan after planning: the
layout of Claude Code's data is set inside it. `create` (about 220 lines, seven parameters) orders
the image, the volumes, the trial, the removal of the old container, and the hold, in one block.
Six fixes were orders of steps inside them: 2c3d7cc5, 9f7f9a6b, 815c673a, 92b058a1, b21930f7, and
5eddd370.

The start's steps become named functions: one that reconciles an existing container with the plan
and returns what it keeps; the layout of Claude Code's data moved into planning, so that the plan
is final when the start begins; and `create` split into preparing the image, preparing the
volumes, replacing the old container, and creating the new one. The bind of git's old copy beside
the volume (SEC-git-config-in-a-volume §17) stays one branch of the reconciling step. Behaviour
stays as it is; `docs/ARCHITECTURE.md` names the steps.

## Acceptance criteria

- [ ] Given the tests of `brood-core`, `brood-api`, and `brood-cli`, when the change lands, then
      they pass unchanged.
- [ ] Given the plan a start receives, when the start runs, then nothing changes it.
- [ ] Given each step, when the change lands, then it takes and returns its state by value or
      reference, with no mutable value shared across steps.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/rebuild.rs`
- ARC-start-steps-in-one-place, API-workspace-rebuilt-from-its-definition §4,
  OPS-claude-data-kept-per-workspace, SEC-git-config-in-a-volume

## Blocked by

- docs/plan/one-place-per-concept/09-the-steps-before-a-start-stand-once-in-core.md
- docs/plan/one-place-per-concept/13-the-rules-of-a-mount-from-the-host-run-in-one-place.md
- docs/plan/one-place-per-concept/14-one-module-holds-the-records-labels.md
- docs/plan/one-place-per-concept/17-the-kind-of-a-source-is-one-type.md
- docs/plan/one-place-per-concept/18-the-phases-of-a-start-live-in-their-own-module.md

## Mode

with the human: the order of a start is where six fixes were, and a move that keeps every test
green may still change an order no test pins.
