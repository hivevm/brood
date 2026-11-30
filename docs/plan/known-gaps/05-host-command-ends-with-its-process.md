# Ticket: brood up waits for the host command's process, not for its output

## What to build

`initializeCommand` runs on the host, and `brood up` reads its output to the end. A command that
leaves a background child holding its output keeps `brood up` waiting after the command itself
ended. It should end with the command's process, and stop reading what its children still hold.

Found in the hand-off of #20, under *Unsure*.

## Acceptance criteria

- [ ] Given an `initializeCommand` of `sleep 30 & echo started`, when `brood up` runs it, then it
  goes on once the shell ended, with `started` shown, without waiting thirty seconds.
- [ ] Given a host command that fails, when `brood up` runs it, then it ends naming the property and
  the status, as today.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`
- SEC-lifecycle-and-host-commands §4.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- a test of `run_on_host` with a real shell decides it;
- its scope is one function, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: where ending the read leaves a child process that outlives `brood up` in a way the test
  cannot bound, the session leaves its state here and hands off.
