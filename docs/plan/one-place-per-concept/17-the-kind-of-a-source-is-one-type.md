# Ticket: the kind of a source is one type with three cases

## What to build

A start's plan tells its source by two flags, `from_url` and `volume_clone`, and a `host_folder`
beside them: three kinds, a local folder, a Git URL cloned into a host folder, and a Git URL cloned
into the volume, in four combinations, one of them meaningless. `workspace.rs` names the flags on
about 40 lines outside its tests. One type with three cases holds the kind and the host folder.
Behaviour stays as it is.

## Acceptance criteria

- [ ] Given the tests of `brood-core`, `brood-api`, and `brood-cli`, when the change lands, then
      they pass unchanged.
- [ ] Given the plan, when the change lands, then it holds neither flag.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/rebuild.rs`
- ARC-workspace-paths-and-clone-targets; `docs/CONVENTIONS.md`, *A start option or refusal has a
  test per source*

## Blocked by

- None (can start immediately)

## Mode

unattended:
- A test decides it: the suites as they stand, unchanged.
- Its scope is isolated to the plan's type, and a wrong result costs one revert.
- It touches none of the parts OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer,
  and counts toward its cap of two.
- A wrong result shows as a red suite; the green suite, unchanged, proves it right.
- Stop: two runs of `scripts/check-all.sh --changed` red on the same test, or a test that must
  change, hand off to the human.
