# Ticket: `..` after a link leads where the link leads

## What to build

`host_parent` resolves `into` from its first component on: each component that exists is resolved
physically, a `..` after it included, and the rest that does not exist yet is kept as written, a
`..` in it taken away with the name before it. A clone into `~/x/../new`, where `~/x` links to
`/data/x`, lands in `/data/new/<repo>` as in 0.10.0, and the start preview names that folder.

## Acceptance criteria

- [ ] Given `~/x` a link to `/data/x` and no `/data/new`, when a start clones into `~/x/../new`,
      then the clone lies in `/data/new/<repo>`, and the start preview named that folder before.
- [ ] Given `/data/new` exists, when the same start runs, then the clone lies in the same folder.
- [ ] Given every case the existing test of `host_parent` and the start preview's tests hold, when
      they run, then they pass unchanged.

## Read first

- Touches: `crates/brood-core/src/git.rs`, `crates/brood-api/tests/api.rs`, `docs/API.md`
- ARC-workspace-paths-and-clone-targets §5; SEC-home-reached-by-named-folders §2:
  `claude::resolved` keeps its rule, since the comparison of paths against the home removes `..`
  and resolves every link; `host_parent` stops using it for `into`.
- From the backlog, 2026-12-24: in 0.10.0 a clone made the folder first and resolved it then, so a
  `..` after a link led where the system follows it. Since 0.10.1, `~/x/../new` clones into
  `~/new/<repo>`, until `/data/new` exists.
- Golden path: the test of `host_parent` in the module `git`, with links made under the test's
  scratch folder.

## Blocked by

- None (can start immediately)

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
