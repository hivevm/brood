# Ticket: Brood keeps at most 16 given-up reads

## What to build

The module `bounded` counts the reads it gave up that have not answered yet. With 16 of them
pending, a further read fails at once, without a thread of its own, with an error that names the
folder and says that 16 reads of folders that do not answer are pending. A read that answers late
frees its place.

## Acceptance criteria

- [ ] Given 16 held reads given up, when a seventeenth read is asked for, then it fails at once
      with that error, and no thread starts for it.
- [ ] Given those, when one held read answers, then the next read runs again.
- [ ] Given the start preview asked for a held folder 17 times, when the last is asked, then it
      answers at once with that error and status `504`.
- [ ] Given no read pending, when the suite runs, then every read runs as before.

## Read first

- Touches: `crates/brood-core/src/bounded.rs`, `crates/brood-api/src/start_preview.rs`,
  `crates/brood-api/tests/api.rs`, `docs/API.md`
- The spec's *Implementation decisions*: a fixed 16 for the whole process.
- docs/backlog/bounded-reads-leave-threads-uncapped.md, which this ticket deletes.
- The seam of ticket 03.

## Blocked by

- docs/plan/patch-0.10.2/03-bound-under-test-and-preview-in-two-arms.md

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
