# Ticket: a check that a test of the API waits by a sleep only inside its helpers

## What to build

A check, run by `scripts/check-all.sh` or as a test of the suite, that fails where a test under
`crates/brood-api/tests/` calls `tokio::time::sleep` outside the wait helper of ticket 05, the
fakes' named delays, and the waits for something not to happen that name the interval they
outlast.

Evidence: the same as ticket 05. A fixed wait cost a flake chain of five pull requests and a
second round of review in #137, and no check saw the new `sleep 3` there.

## Acceptance criteria

- [ ] Given a test that calls `tokio::time::sleep` outside those places, when the check runs,
      then it fails and names the file and the line.
- [ ] Given the tests as ticket 05 leaves them, when the check runs, then it passes.
- [ ] Given the check's cases, when its self-test runs, then each case above is a row of its
      table, as `docs/CONVENTIONS.md` asks of a check.

## Read first

- Touches: `crates/brood-api/tests/`, `scripts/check-all.sh` or a test beside the API tests
- `docs/CONVENTIONS.md`, the entries on waits and on a check's cases; ticket 04 of
  revision-2026-12-24 (81775956), the check of the page tests' navigation, as the golden path

## Blocked by

- docs/plan/revision-2026-12-25/05-the-api-tests-wait-for-the-state-they-read.md

## Mode

with the human: how a sleep marks itself as allowed, and where a project check lives, are the
human's choice.
