# Ticket: The handbook's examples name what each command takes

## What to build

The review of #45 found three must-fixes in `docs/HANDBOOK.md`: examples named a Workspace
where the command takes a container. `crates/brood-cli/tests/handbook.rs` holds the tables to the
commands and properties, but not the examples to the arguments.

The test reads each `brood …` example of the handbook and checks its arguments against the
command's arguments in `clap`: a subcommand that exists, flags it has, and the count of its
positional arguments.

## Acceptance criteria

- [ ] Given an example with a flag the command lacks, when the tests run, then a test fails naming
  the line.
- [ ] Given the handbook as it is, then the test passes.

## Read first

- Touches: `crates/brood-cli/tests/handbook.rs`, `docs/HANDBOOK.md`
- Golden path: the tests of `handbook.rs`.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- Decided by test: the two criteria, the first made to fail once by a wrong flag.
- Isolated: one test; a wrong result costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red test; the first criterion proves it right.
- Stop: after three attempts at a criterion that stays red, the session leaves its state here and
  hands off.
