# Ticket: a check that a test of the API waits by a sleep only inside its helpers

## What to build

A check, declared in `nuc.toml` or run as a test of the suite, that fails where a test under
`crates/brood-api/tests/` waits by `tokio::time::sleep` or `std::thread::sleep`, or by a `sleep`
in the command of a Session it runs that stands for time before the output the test reads next,
as in `sleep 3; echo …`. It passes such a wait inside the wait helper of ticket 05, the fakes'
named delays, and the waits that keep a time and name what they outlast. A `sleep` that keeps a
process running, such as `exec sleep 60`, or paces a loop on a gate file, such as
`until [ -e … ]; do sleep 0.05`, stays.

Evidence: the same as ticket 05. Fixed waits cost two red runs of CI on `main`, a backlog entry,
a ticket and its fix (#135 to #137), and a second round of review in #137, and no check saw the
new `sleep 3` in the command of a Session there.

## Acceptance criteria

- [ ] Given a test that calls `tokio::time::sleep` outside those places, when the check runs,
      then it fails and names the file and the line.
- [ ] Given a test that calls `std::thread::sleep` outside those places, when the check runs,
      then it fails and names the file and the line.
- [ ] Given a test that runs a Session whose command is `sleep 3; echo …`, outside those places,
      when the check runs, then it fails and names the file and the line.
- [ ] Given a test whose Session's command is `exec sleep 60` or a loop that sleeps on a gate
      file, when the check runs, then it passes.
- [ ] Given the tests as ticket 05 leaves them, when the check runs, then it passes.
- [ ] Given the check's cases, when its self-test runs, then each case above is a row of its
      table, as `docs/CONVENTIONS.md` asks of a check.

## Read first

- Touches: `crates/brood-api/tests/`, `nuc.toml` and a script of its own, or a test beside the API
  tests
- `docs/CONVENTIONS.md`, the entries on waits and on a check's cases; ticket 04 of
  revision-2026-12-24 (81775956), the check of the page tests' navigation, as the golden path

## Blocked by

- docs/plan/revision-2026-12-25/05-the-api-tests-wait-for-the-state-they-read.md

## Mode

with the human: how a sleep marks itself as allowed, and where a project check lives, are the
human's choice.
