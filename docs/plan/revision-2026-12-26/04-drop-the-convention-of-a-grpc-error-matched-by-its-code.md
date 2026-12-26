# Ticket: drop the convention that a gRPC error is matched by its code

## What to build

The rule to drop of this revision (NUC-design-is-revised §7). `docs/CONVENTIONS.md` holds *A gRPC
error is matched by its code, never its message*, added on 2026-12-08 by 44b941c4: tonic's
`Unimplemented` of an older server carries no message, so a hint keyed to its text never showed.
Since the last design revision, on 2026-12-25, no change matched a gRPC error: the work of
one-place-per-concept changed `brood-client` (`observe_process`, the forwards' citations), and no
line it added reads a `tonic::Status`. So the entry prevented nothing in that time. The matches
in the tree compare `status.code()`: `crates/brood-client/src/forward.rs` at about line 687,
`is_not_found`, `fell_behind`, and `is_taken` of `crates/brood-client/src/lib.rs`, and
`crates/brood-api/src/lib.rs` at about line 2019. `is_taken` compares the message
`brood_proto::TAKEN` beside the code `FailedPrecondition`, since 73cc1016 of 2026-12-07, a day
before the entry. No ADR or criterion cites the entry.

Drop the entry. The maintainer decided on 2026-12-26, in the design revision, to drop it.

## Acceptance criteria

- [ ] Given the change, when it lands, then `docs/CONVENTIONS.md` holds the entry no more, and no
      other file cites it.

## Read first

- Touches: `docs/CONVENTIONS.md`
- NUC-design-is-revised §7, NUC-decisions-cite-tests §2

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the rules `docs/` of `nuc check` and a search of the tree for the entry's title decide the
  criterion;
- the scope is one entry of `docs/CONVENTIONS.md`, and a wrong result costs one revert;
- it touches nothing the harness ADR keeps with the human (OPS-agents-work-tickets-in-parallel §6),
  and it is one ticket under its cap of two open at once (OPS-agents-work-tickets-in-parallel §5),
  since the maintainer decided the drop;
- a wrong result shows as a citation of the entry left in the tree; the search finding none
  proves it right;
- the stop: where a file outside `docs/CONVENTIONS.md` cites the entry, the session leaves its
  state here and hands off.
