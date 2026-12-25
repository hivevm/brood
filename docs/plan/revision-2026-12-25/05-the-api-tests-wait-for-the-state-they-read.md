# Ticket: the API tests wait for the state they read next, never for a time

## What to build

`crates/brood-api/tests/api.rs` holds fixed waits that stand in for "the poll found it": a bare
`sleep` followed by an assertion that a poll or a spawned task acted. Among them:

- the spans test
  `serve_sends_its_spans_the_metrics_and_the_logs_of_its_workspaces_to_the_collector`, which
  waits by `sleep 3; …; sleep 2`;
- waits of 300 ms to 500 ms after a close or a detach, at about lines 3361, 3673, 3712, and 3744;
- waits that keep a time: for something not to happen, at about lines 1346, 4093, and 4123, and
  the 4 s at about line 4110, which lets time pass between two settings. Each names what it
  outlasts, such as the poll interval.

Each waits for the state it reads next instead: a watcher attached, a line read, a setting taken
up. The deadline loop written about 30 times by hand, in `api.rs` and `tests/page/mod.rs`, becomes
one helper. The waits for something not to happen keep a time, and name the interval of the poll
they outlast, such as the look for Sessions every 2 seconds.

Evidence: the flaky collector tests, #135 to #137. Three races were found, and none was seen
without a sleep added to widen it. The review of #137 found the same class in the new test
(9a6deca4), and it took a second round. `docs/CONVENTIONS.md` gains the entry *A test waits for
the state it reads next, never for a time* in this revision.

## Acceptance criteria

- [ ] Given each wait of the first two bullets above, when the change lands, then it waits on a
      state it observes, with a deadline that only fails a run that hangs.
- [ ] Given the API tests, when they run in a loop under load as #137 ran them, then none fails.
- [ ] Given a wait that keeps a time, when it stays, then it names what it outlasts, such as the
      poll interval.

## Read first

- Touches: `crates/brood-api/tests/api.rs`, `crates/brood-api/tests/page/mod.rs`
- `docs/CONVENTIONS.md`, the entry on waits; the hand-off of #137

## Blocked by

- None (can start immediately)

## Mode

with the human: what a wait can observe may need a seam in `brood serve`, which is the
product's interface, not the test's.
