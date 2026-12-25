# Ticket: a new container's creation is four named steps

## What to build

`create` of `workspace.rs` (about 220 lines, seven parameters) makes the image, sets the security
option of host binds, and holds an old writer still. Its async block `replace` then makes the
volumes, runs the trial, and removes the old container. After it, `create` writes or removes git's
volume, forgets the old display, and creates the new container. The volumes and the replacement
share one error path, which resumes the held writer. Fixes of orders of steps inside it: 9f7f9a6b
(the volume of Claude Code's data made after the trial) and 2c3d7cc5.

`create` becomes four named functions, each taking what it needs and returning what the next
needs:

- preparing the image, the security option, and the hold of an old writer;
- preparing the volumes;
- replacing the old container: the trial and the removal, on the error path shared with the
  volumes, which resumes the held writer;
- creating the new one: writing or removing git's volume, forgetting the old display, and the
  create.

The order of API-workspace-rebuilt-from-its-definition §4 stays, and `docs/ARCHITECTURE.md` names
the steps. Behaviour stays as it is.

## Acceptance criteria

- [ ] Given the tests of `brood-core`, `brood-api`, and `brood-cli`, when the change lands, then
      they pass unchanged.
- [ ] Given a rebuild whose writer's image cannot be pulled, when it runs, then the old container
      stays, by `a_rebuild_writes_the_volume_once_the_old_container_is_gone_and_none_removes_it`
      as it stands.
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
