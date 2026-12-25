# Ticket: a new container's creation is four named steps

## What to build

`create` of `workspace.rs` (about 220 lines, seven parameters) orders the image, the volumes, the
trial, the removal of the old container, and the hold of the new one, in one async block
`replace`. Fixes of orders of steps inside it: 9f7f9a6b (the volume of Claude Code's data made
after the trial) and 2c3d7cc5.

`create` becomes four named functions: preparing the image, preparing the volumes, replacing the
old container, and creating the new one. Each takes what it needs and returns what the next needs.
The order of API-workspace-rebuilt-from-its-definition §4 stays, and `docs/ARCHITECTURE.md` names
the steps. Behaviour stays as it is.

## Acceptance criteria

- [ ] Given the tests of `brood-core`, `brood-api`, and `brood-cli`, when the change lands, then
      they pass unchanged.
- [ ] Given a rebuild whose volumes cannot be made, when it runs, then the old container stays, by
      the test as it stands.
- [ ] Given `create`, when the change lands, then it calls the four steps in order and holds no
      step's work itself.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/rebuild.rs`
- API-workspace-rebuilt-from-its-definition §4, OPS-claude-data-kept-per-workspace §3 and §8,
  SEC-git-config-in-a-volume §5 and §6

## Blocked by

- docs/plan/one-place-per-concept/07-one-place-for-a-workspaces-own-volume.md
- docs/plan/one-place-per-concept/09-the-steps-before-a-start-stand-once-in-core.md
- docs/plan/one-place-per-concept/17-the-kind-of-a-source-is-one-type.md
- docs/plan/one-place-per-concept/18-the-phases-of-a-start-live-in-their-own-module.md

## Mode

with the human: the order of a rebuild is where its fixes were, and a move that keeps every test
green may still change an order no test pins.
