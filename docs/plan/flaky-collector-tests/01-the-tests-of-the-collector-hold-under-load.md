# Ticket: the tests of what reaches the collector pass under the load of a full run

## What to build

Three API tests of what `brood serve` sends to the collector have failed under a full run and
passed alone. A flaky test is a defect, not noise
([`AGENTS.md` §5](../../../AGENTS.md#5-quality-bar--definition-of-done)).
This ticket finds the cause of each failure and removes it, in the code or in the test, so that
each test passes under the load of a full run.

The failures, from the two backlog entries this ticket replaces:

- `no_line_written_across_a_short_pause_arrives_twice` failed twice: on 2026-12-23 under a full
  `cargo test --workspace` on `feat/home-gh-git-3`, its message not kept, and on 2026-12-24 under
  a full `cargo test -p brood-api` on `fix/0.10.1`, in `logged`, with "the collector lacks …"
  after its 20 seconds. A line did not arrive; none arrived twice.
- Its neighbour
  `a_line_held_back_by_a_pause_arrives_once_a_second_pause_begins_before_it_is_read_again`
  failed once on 2026-12-24 under `scripts/check-all.sh` on `feat/patch-0.10.2`: the collector
  lacked the line `before-the-held-pause`, the first line, written before any pause.
- `serve_sends_its_spans_the_metrics_and_the_logs_of_its_workspaces_to_the_collector` failed once
  on 2026-12-25 under the pre-push hook's `cargo test --workspace --locked` on
  `chore/release-0.10.1`. The run printed
  `{"error":"the Brood Server refused the call: no process Session 3 in this server"}`; which
  assertion failed was not kept. Session 3 is likely the detached Session, the third the test
  starts. The refusal is the one an attach gets for a Session the Brood Server no longer holds. It
  may come from the watcher of a Session's output asking for a Session that had ended and was
  gone, a race between a Session's end and the look for Sessions. It may as well come from the
  test's own attach to the detached Session's output near its end. Neither is confirmed.

None of the branches touched what the tests run. Each passed again alone, several times.

The first two share the follower of a Workspace's log and the helpers `exporting_logs`, `logged`,
`times_logged`, and the fake log's `handled`; the third shares the collector and the export. The
session may find that they have one cause or several, and must say which.

## Acceptance criteria

- [ ] Given each of the three tests, when it runs in a loop under the load of a full run, then the
      session has either reproduced its failure with the whole output kept, the line that was
      missing or the assertion that failed, and when the export was turned on again, or has
      written down how many runs under which load did not reproduce it.
- [ ] Given a reproduced failure, when the cause is found, then the hand-off names it, and says
      whether it lies in the code under test or in the test.
- [ ] Given a cause in the code, when it is fixed, then a test that fails before the fix and
      passes after pins it, per
      [`AGENTS.md` §5](../../../AGENTS.md#5-quality-bar--definition-of-done).
- [ ] Given a cause in the test, when it is fixed, then the test still asserts every line once and
      no line twice; no deadline is lengthened, no retry added, and no assertion dropped to make it
      pass.
- [ ] Given the fix, when the loop that reproduced the failure runs at least ten times as many
      runs as it needed to fail, then no run fails, and `scripts/check-all.sh` passes.

## Read first

- Touches: `crates/brood-api/tests/api.rs` (the three tests, `collector`, `holds`,
  `exporting_logs`, `logged`, `times_logged`, and the fake log's `handled`),
  `crates/brood-api/src/telemetry.rs` (the follower of a Workspace's log, which keeps a place per
  stream so that a pause neither loses nor doubles a line, and the watcher of a Session's output),
  `crates/brood-server/src/process.rs` (the refusal of an attach to a Session it no longer holds)
- `docs/adr/OPS-one-collector-shown-per-signal.md` and
  `docs/adr/API-settings-file-with-program-keys.md`, which the tests verify
- The seam: the API tests over `Served`, the fake engine, and the test's own collector

## Blocked by

- None (can start immediately)

## Mode

with the human: the cause is not known, and a fix in the follower or the watcher changes what
reaches the collector. The session must stop and hand off when no failure reproduces within two
hours of looping, with what it ran recorded, rather than change code on a guess.
