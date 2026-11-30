# Ticket: A port whose listener fails stops alone

## What to build

Since the holder of forwards in `brood-client` (#23), one accept error of a forwarded port ends the
whole holding: every port of the Workspace closes, in `brood forward` and in `brood serve`. Before,
only that port stopped. The holder keeps the other ports and reports the one that failed.

Found in the review of the ticket work of the design revision (#23).

## Acceptance criteria

- [ ] Given two forwarded ports, when one listener fails, then the other keeps serving, and the
  holder reports the failed port.
- [ ] Given the tunnel's ping failing, when the holder sees it, then every listener closes, as
  today.

## Read first

- Touches: `crates/brood-client/src/forward.rs`, `crates/brood-client/tests/forward.rs`
- API-ports-forwarded-through-tunnel §6, §7.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the tests of `brood-client` decide it;
- its scope is the holder, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: where the failure of a listener cannot be provoked in a test, the session leaves its
  state here and hands off.
