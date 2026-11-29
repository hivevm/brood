# Ticket: Decide what a start refuses and runs before `up_with` calls the engine

## What to build

`workspace::up_with` decides in one function what a start refuses, which host command runs, which
lifecycle commands run, and how the mounts merge, between its calls to the engine. The decision
moves into a function of its own that takes the Definition, the existing Workspace, and the
options, and returns what to do, tested without the fake Backend. `up_with` then carries it out.

Found by the design revision of the spec nuc-definitions. The evidence: the review of ticket 03
found, as a must-fix, that a Git URL's `initializeCommand` was refused only after the image was
pulled and the Features installed. The order of refusals and engine calls inside one long function
hid it.

## Acceptance criteria

- [ ] Given a Definition with `initializeCommand` from a Git URL without `allowHostCommand`, when
  the decision is taken for a new, a stopped, and a running Workspace, then it refuses the first
  two and runs no host command for the third, decided by a unit test without a Backend.
- [ ] Given a created, a started, and a running Workspace with and without the create marker,
  when the decision is taken, then it names the create and start commands as
  SEC-lifecycle-and-host-commands §3 says, decided by a unit test without a Backend.
- [ ] Given the existing tests of `workspace.rs` on the fake Backend, when they run, then each
  passes unchanged.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`
- SEC-lifecycle-and-host-commands §3, §4, §6; ARC-workspaces-recorded-as-container-labels.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the tests above decide it, and the existing tests pin the behaviour;
- its scope is one module, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session
  claims it only while fewer than two tickets worked by an agent are open;
- a wrong result shows as a changed existing test; the revert undoes it;
- the stop: where an existing test has to change, the session stops and hands off.
