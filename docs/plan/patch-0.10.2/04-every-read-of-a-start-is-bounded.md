# Ticket: Every read of a start's folder is bounded

## What to build

A start of a local folder, a rebuild of one, and a clone into a host folder read their folder within
one budget of 10 seconds that begins at the first read: the reads of the definition, of its links,
of `.git/config`, and the canonicalize calls after the first, not only the first. Each read runs
bounded with what is left of the budget. The engine's calls between the reads, such as listing the
containers, do not count against it, so that a slow engine is never told as a folder that does not
answer.

## Acceptance criteria

- [ ] Given a folder whose first read answers and whose later read a test holds, when a start of
      that folder runs, then it fails with the error that names the folder and the bound.
- [ ] Given the same for a clone into a host folder, when the clone's later read of `.git/config`
      or of its links is held, then the clone fails so too.
- [ ] Given a local folder whose later read a test holds, when a rebuild of its Workspace runs,
      then the rebuild fails with that error.
- [ ] Given a folder that answers, when a start runs, then it plans as before, and the existing
      tests of a start and of a clone pass unchanged.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/git.rs`,
  `crates/brood-core/src/bounded.rs`, `crates/brood-core/src/rebuild.rs`
- The spec's *Implementation decisions*: one budget, the engine's calls outside it.
- From the backlog, 2026-12-24: where cached attributes, such as within NFS's `actimeo`, let the
  first read answer, the later reads hang the start: `refuse_host_links` of `.git/config` in a
  clone, and the reads of `plan_folder`, `asks_first`, `container_of_clone`, and
  `refuse_links_to_definition`. `plan_by_folder` alternates them with the engine's calls, such as
  `backend.list` in `container_of_clone`.
- The seam of ticket 03.

## Blocked by

- docs/plan/patch-0.10.2/03-bound-under-test-and-preview-in-two-arms.md

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
