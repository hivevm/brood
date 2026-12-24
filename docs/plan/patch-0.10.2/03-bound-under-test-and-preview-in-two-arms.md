# Ticket: The 10 second bound under test, and the start preview in two arms

## What to build

A test seam for the module `bounded`, through which a test holds the read of a folder, and tests
through it that a start of a local folder, a clone into a host folder, and the start preview give
the folder up after the bound, the preview with `504`. The start preview reads a Git URL and a
local folder in two arms of its own, with its answer unchanged.

## Acceptance criteria

- [ ] Given a folder whose read a test holds, when a start of that folder runs, then it fails with
      the error that names the folder and the bound, within the bound and a margin.
- [ ] Given the same, when a clone into that host folder runs, then it fails so too.
- [ ] Given the same, when the start preview is asked for that folder, then it answers `504` with
      that error.
- [ ] Given the seam left unset, when the suite runs, then every read goes to the file system as
      before.
- [ ] Given the start preview's existing tests, when they run after the preview is cut into two
      arms, then they pass unchanged.

## Read first

- Touches: `crates/brood-core/src/bounded.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-core/src/git.rs`, `crates/brood-api/src/start_preview.rs`,
  `crates/brood-api/tests/api.rs`
- API-host-folders-listed-by-name §5 and *Enforcement*; ARC-workspace-paths-and-clone-targets.
- Golden path: the tests of the module `bounded`, and the start preview's tests in the API's
  tests. The bound in a test is short, such as 20 milliseconds, as those tests take it.
- docs/backlog/bounded-folder-reads-are-untested-where-they-are-used.md and
  docs/backlog/start-preview-branches-on-git-url-five-times.md, which this ticket deletes.

## Blocked by

- None (can start immediately)

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
