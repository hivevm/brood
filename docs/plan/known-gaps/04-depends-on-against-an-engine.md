# Ticket: dependsOn and the install order are proven against an engine

## What to build

The dependencies of a Feature and the order of installation are tested on the fake Backend alone:
the Features of the integration tests have no `dependsOn`. A test in the job `integration` starts a
definition whose Feature depends on another, and finds both installed in their order.

Found in the hand-off of #20, under *Unsure*.

## Acceptance criteria

- [ ] Given a definition with a published Feature that has a `dependsOn`, when the integration test
  runs `brood up`, then both Features are installed, the dependency first, and the lockfile pins
  both.
- [ ] Given that test, when the job `integration` runs it, then it passes within the job's timeout.

## Read first

- Touches: `crates/brood-cli/tests/workspaces.rs`
- OPS-engine-tests-in-ci-alone; the convention "An integration test reads a terminal as a terminal"
  in `docs/CONVENTIONS.md`.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the integration test decides it in CI;
- its scope is one test, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: after two red runs of the job `integration`, or where no published Feature with
  `dependsOn` serves, the session leaves its state here and hands off.
