# Ticket: `..` after a link leads where the link leads

## What to build

`host_parent` resolves `into` from its first component on: each component that exists is resolved
physically, a `..` after it included, and the rest that does not exist yet is kept as written. A
clone into `~/x/../new`, where `~/x` links to `/data/x`, lands in `/data/new/<repo>` as in 0.10.0,
and the start preview names that folder.

## Acceptance criteria

- [ ] Given `~/x` a link to `/data/x` and no `/data/new`, when a start clones into `~/x/../new`,
      then the clone lies in `/data/new/<repo>`, and the start preview named that folder before.
- [ ] Given `/data/new` exists, when the same start runs, then the clone lies in the same folder.
- [ ] Given every case the existing test of `host_parent` and the start preview's tests hold, when
      they run, then they pass unchanged.

## Read first

- Touches: `crates/brood-core/src/git.rs`, `crates/brood-core/src/claude.rs`,
  `crates/brood-api/tests/api.rs`, `docs/API.md`
- ARC-workspace-paths-and-clone-targets §5.
- docs/backlog/new-clone-folder-after-a-link-and-dots-is-lexical.md, which this ticket deletes.
- Golden path: the test of `host_parent` in the module `git`, with links made under the test's
  scratch folder.

## Blocked by

- None (can start immediately)

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
