# Ticket: the phases of a start live in a module of their own

## What to build

`Phase`, `Progress`, and `Outcome` stand in `workspace.rs`. `build`, `features`, `display`, and
`rebuild` import them from there, while `workspace` calls those modules, so the modules depend on
each other in a cycle. A module of their own holds them, and `workspace` re-exports nothing of
them. Behaviour stays as it is.

## Acceptance criteria

- [ ] Given the tests of `brood-core`, `brood-api`, and `brood-cli`, when the change lands, then
      they pass unchanged.
- [ ] Given `build`, `features`, `display`, and `rebuild`, when the change lands, then none
      imports from `workspace` for a phase.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/build.rs`,
  `crates/brood-core/src/features.rs`, `crates/brood-core/src/display.rs`,
  `crates/brood-core/src/rebuild.rs`, and the users of `Phase` in `brood-api` and `brood-cli`
- ARC-crates-with-local-api

## Blocked by

- None (can start immediately)

## Mode

unattended:
- A test decides it: the suites as they stand, unchanged.
- Its scope is a move of three types, and a wrong result costs one revert.
- It touches none of the parts OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer,
  and is claimed only while fewer than two agent tickets are open
  (OPS-agents-work-tickets-in-parallel §5).
- A wrong result shows as a red suite or build; the green suite, unchanged, proves it right.
- Stop: two runs of `scripts/check-all.sh --changed` red on the same test, or a change of a
  public name the API's or CLI's output shows, hand off to the human.
