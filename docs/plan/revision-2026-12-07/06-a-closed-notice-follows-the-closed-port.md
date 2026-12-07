# Ticket: The notice that a found port closed comes after its host port closed

## What to build

The holder of `crates/brood-client/src/forward.rs` closes the host port of a found port that no
longer listens by `task.abort()`, and reports `Notice::Closed` at once. An abort only asks: the
task, and the listener it owns, drops when the runtime gets to it. A holder's user that acts on
the notice can find the host port still open.

The test `a_port_a_process_opens_is_served_until_it_stops_and_an_ignored_one_is_not` of
`crates/brood-client/tests/forward.rs` binds the host port right after the notice. It failed
with "the host port stayed open" in a full run of `scripts/check-all.sh` on 2026-12-07, at
a47f1ac, and passed in eight runs of its own. A flaky test is a defect
([`AGENTS.md` §5](../../../AGENTS.md#5-quality-bar--definition-of-done)).

The holder reports `Closed` only once the task ended, by awaiting the aborted task's handle, so
that the notice tells the truth. The UDP port's close follows the same order.

## Acceptance criteria

- [ ] Given a found TCP port that stops listening, when the holder reports `Closed`, then its host
  port is free at that moment.
- [ ] Given a found UDP port that stops being bound, then the same holds for its host port.
- [ ] The test of the found port holds under load: twenty runs of it beside a run of the whole
  suite pass, and the hand-off names how this was checked.

## Read first

- Touches: `crates/brood-client/src/forward.rs`, `crates/brood-client/tests/forward.rs`
- API-ports-found-and-forwarded §5, §9.
- CONVENTIONS: a loop of `select!` polls only what it may poll again.
- Seam: `crates/brood-client/tests/forward.rs`.

## Blocked by

- None (can start immediately)

## Mode

unattended:
- a test decides its criteria;
- it changes one function of one module, which one revert undoes;
- it touches neither the protocol nor an ADR the harness keeps with the human;
- a wrong result shows as a red test; the run under load proves it right.

Stop after two runs of `scripts/check-all.sh` that stay red, or where the order cannot hold
without changing what `hold` returns.
