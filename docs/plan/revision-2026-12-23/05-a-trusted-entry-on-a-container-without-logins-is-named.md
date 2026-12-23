# Ticket: a test decides that a trusted entry on a container without logins is named

## What to build

A start of an existing container whose labels name no login, of a source the list of trusted
sources now gives logins to, cannot add them: a container gets its logins only when it is created.
`bring_up` in `crates/brood-core/src/workspace.rs` then names the entry's logins in the phase
`not-applied` with how to make the container anew (`let given = (bare && matches!(plan.trust,
Trust::Given(..)))…`, SEC-logins-given-from-host).

No test decides it. The hand-off of #106 (8261b15f, *Follow-ups, for the maintainer to file*) asks
for one, and nobody filed it. The design revision of 2026-12-23 replaced `given` by `None` in that
line: the tests of `brood-core` passed, 356 run and one ignored, and no test of `brood-api` or
`brood-cli` names a trusted entry beside the phase.

## Acceptance criteria

- [ ] Given a clone Brood recorded whose container has the logins label `none`, and a trusted
      entry that gives that source the host's logins, when the user starts it again, then the phase
      `not-applied` names the entry's logins and `--logins`, and the container keeps none.
- [ ] Given the same container with the label of another login, when it starts again, then no
      phase names the entry: one with another login was asked for.
- [ ] Given the line that sets `given` replaced by `None`, when the tests run, then the new test
      fails, as the hand-off records.
- [ ] The tests cover each source a trusted entry applies to: a clone in the volume and a clone in a
      host folder.

## Read first

- Touches: `crates/brood-core/src/workspace.rs` (`bring_up`, its tests of trusted sources)
- `docs/adr/SEC-logins-given-from-host.md`, its clauses on trusted sources
- `docs/CONVENTIONS.md`: "A start option or refusal has a test per source"

## Blocked by

- None (can start immediately)

## Mode

unattended, under NUC-large-work-is-planned §10:

- a test decides it, and the mutation above shows the test can fail;
- it touches the tests of one module, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel keeps with the human, and fits its cap;
- a wrong result is noticed by the review and undone by a revert;
- the session stops and hands off where the behaviour the test finds differs from the one
  described here, since that would be a defect to decide, not a test to write.
