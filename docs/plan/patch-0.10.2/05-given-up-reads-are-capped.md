# Ticket: Brood keeps at most 16 given-up reads

## What to build

The module `bounded` counts the reads it gave up that have not answered yet, in a count of its own:
the process has one for all its reads, and a test makes one for itself, so that filling it touches
no other test. With 16 of them pending, a further read fails at once, without a thread of its own,
with an error that names the folder and says that 16 reads of folders that do not answer are
pending. A read that answers late frees its place.

The start preview answers a read the cap refuses with `504` and that error, as `docs/API.md` says.
No test decides it, since filling the process's own count would hit the API's other tests; the
review checks it.

## Acceptance criteria

- [ ] Given a count of a test's own with 16 held reads given up, when a seventeenth read is asked
      for, then it fails at once with that error, and its read is never called, as the seam of
      ticket 03 sees.
- [ ] Given those, when one held read answers, then the next read runs again.
- [ ] Given no read pending, when the suite runs, then every read runs as before.

## Read first

- Touches: `crates/brood-core/src/bounded.rs`, `crates/brood-api/src/start_preview.rs`,
  `docs/API.md`
- The spec's *Implementation decisions*: a cap of 16, one count per process.
- From the backlog, 2026-12-24: `within` runs each read in an OS thread of its own; a read it gives
  up keeps its thread until the folder answers. Before 0.10.1 the preview's read ran on tokio's
  blocking pool, which caps it. The page asks for a start preview on every key typed into the
  source field (`askSource` in the page).
- The seam of ticket 03.

## Blocked by

- docs/plan/patch-0.10.2/03-bound-under-test-and-preview-in-two-arms.md

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
