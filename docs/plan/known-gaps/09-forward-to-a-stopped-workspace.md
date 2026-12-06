# Ticket: brood forward names a stopped Workspace instead of the engine's exec error

## What to build

`brood forward <name>` on a Workspace whose container is stopped ends with the engine's error of the
exec that would place the server. It should say that the Workspace is stopped and how to start it,
as other commands do.

Found in the review of tickets 02 to 04 of nuc-definitions (#20).

## Acceptance criteria

- [ ] Given a stopped Workspace, when the user runs `brood forward` on it, then it ends naming the
  Workspace as stopped and `brood up` as the way to start it.
- [ ] Given a running Workspace, when the user runs `brood forward`, then it forwards as today.

## Read first

- Touches: `crates/brood-cli/src/main.rs`, `crates/brood-core/src/workspace.rs`
- API-ports-forwarded-through-tunnel §6.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- a test on the fake Backend decides the refusal;
- its scope is one command, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: where the state of the container is not known before the exec, the session leaves its
  state here and hands off.
