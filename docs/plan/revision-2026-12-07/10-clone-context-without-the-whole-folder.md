# Ticket: A clone's build context comes without what .dockerignore leaves out

## What to build

A host folder's context is filtered by `.dockerignore` while it is read. A clone in the volume's
context comes whole from the engine's archive, as one buffer, and is filtered only after. A clone
with several gigabytes in a folder its `.dockerignore` names, such as `node_modules` or
`target`, holds all of it in memory during `brood up`. The second review of #39 found this.

The download streams: the archive is read entry by entry as the engine sends it, and an entry
left out is skipped without being kept. Or a helper in the clone packs only what is kept. The
session weighs the two and says which it chose.

## Acceptance criteria

- [ ] Given a clone whose context holds a large folder that `.dockerignore` names, when its image
  is built, then the memory `brood up` holds stays near the size of what is sent, not of the
  folder; a test with the fake Backend shows the left-out bytes never kept.
- [ ] Given a clone without `.dockerignore`, then the build sends what it sends today, and its
  tag is the same.
- [ ] Given the symbolic link check of ticket 07, then it holds for the new read.

## Read first

- Touches: `crates/brood-core/src/lib.rs`, `crates/brood-core/src/docker.rs`,
  `crates/brood-core/src/fake.rs`, `crates/brood-core/src/build.rs`, `crates/brood-core/src/git.rs`
- ARC-images-built-from-dockerfile §3; ARC-backends-start-containers.
- Golden path: `read_archive` in `build.rs`, and `download` of the Docker Backend.
- Seam: the fake Backend; one engine test in CI of a clone with a `.dockerignore`.

## Blocked by

- docs/plan/revision-2026-12-07/07-reads-of-a-clone-stay-in-it.md

## Mode

with the human: it widens or changes the Backend, a trait every engine implements, and its
engine test runs in CI alone.
