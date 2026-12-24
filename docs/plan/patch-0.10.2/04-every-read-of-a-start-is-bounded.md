# Ticket: Every read of a start's folder is bounded

## What to build

A start of a local folder, and a clone into a host folder, read their folder under one bound of 10
seconds as a whole: the reads of the definition, of its links, of `.git/config`, and the
canonicalize calls after the first, not only the first read.

## Acceptance criteria

- [ ] Given a folder whose first read answers and whose later read a test holds, when a start of
      that folder runs, then it fails with the error that names the folder and the bound.
- [ ] Given the same for a clone into a host folder, when the clone's later read of `.git/config`
      or of its links is held, then the clone fails so too.
- [ ] Given a folder that answers, when a start runs, then it plans as before, and the existing
      tests of a start and of a clone pass unchanged.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/git.rs`,
  `crates/brood-core/src/bounded.rs`, `crates/brood-core/src/rebuild.rs`
- The spec's *Implementation decisions*: the reads run together in one bounded read.
- docs/backlog/only-a-starts-first-read-of-its-folder-is-bounded.md, which this ticket deletes.
- The seam of ticket 03.

## Blocked by

- docs/plan/patch-0.10.2/03-bound-under-test-and-preview-in-two-arms.md

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
