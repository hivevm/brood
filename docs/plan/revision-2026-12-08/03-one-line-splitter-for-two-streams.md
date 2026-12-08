# Ticket: One line splitter for a process's two streams

## What to build

Five places split a Session's stdout and stderr into lines and match a pattern on them, each
pairing `telemetry::Lines` per stream by hand: `run::Watching` of `crates/brood-cli/src/run.rs`,
and `open_when_ready`, `start_background`, `follow_log`, and `SessionLines` of `brood-api`. The
review of #48 found one buffer shared by two streams, fixed in `open_when_ready` alone by
20a29dd. `Lines` sits in `telemetry` though `run` uses it.

One splitter, in `run` or a module of its own, keeps a buffer per stream; the five places use it.

## Acceptance criteria

- [ ] Given output whose line is split across stdout and stderr chunks, when the splitter reads it,
  then each stream's lines come whole and unmixed; a unit test decides it.
- [ ] Given the five places, then each uses the one splitter, and `run` takes nothing from
  `telemetry`.

## Read first

- Touches: `crates/brood-api/src/lib.rs`, `crates/brood-api/src/run.rs`,
  `crates/brood-api/src/telemetry.rs`, `crates/brood-cli/src/run.rs`

## Blocked by

- None (can start immediately)

## Mode

unattended:

- Decided by test: the two criteria.
- Isolated: line splitting; a wrong result costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red test; the unit test proves it right.
- Stop: after three attempts at a criterion that stays red, the session leaves its state here and
  hands off.
