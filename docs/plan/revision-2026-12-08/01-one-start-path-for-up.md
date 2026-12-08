# Ticket: `brood up` starts a local folder through `workspace::start`

## What to build

`brood up` repeats the local-folder branch of `workspace::start`: the `--into` refusal, `plan`,
and a copy of the request's flags into `Plan` field by field (`crates/brood-cli/src/main.rs`,
`brood up`; `crates/brood-core/src/workspace.rs`, `start`). The copy dropped `--display` for a
local folder, which the review of #48 found as a must-fix and 20a29dd fixed by a third hand copy.

`brood up` calls `workspace::start` alone, as the API's start stream does. The checks that need
no engine still come first: `start`, or a function it calls, refuses a bad Definition before it
connects to the engine. The flags of a request are held in one place, so a new flag cannot be
dropped on one path.

## Acceptance criteria

- [ ] Given a local folder and `--display`, `--allow-host-command`, or `--allow-host-ports`, when
  `brood up` plans it, then the plan carries each flag; a test of `brood-core` decides it
  through the fake Backend.
- [ ] Given a Definition outside the subset, when `brood up` runs, then it ends before it connects
  to the engine, as before.
- [ ] Given `brood-cli`, then it builds no `Plan` and copies no flag of a request.

## Read first

- Touches: `crates/brood-cli/src/main.rs`, `crates/brood-core/src/workspace.rs`
- ARC-start-steps-in-one-place, ARC-crates-with-local-api.
- Golden path: the API's start stream, which calls `workspace::start` alone.
- Seam: the tests of `workspace.rs` on the fake Backend.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- Decided by test: the three criteria, the first one made to fail once by dropping a flag.
- Isolated: the start of a local folder; a wrong result costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red test or engine test; the first criterion proves it right.
- Stop: after three attempts at a criterion that stays red, the session leaves its state here and
  hands off.
