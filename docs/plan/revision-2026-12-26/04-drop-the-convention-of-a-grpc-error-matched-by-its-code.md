# Ticket: drop the convention that a gRPC error is matched by its code

## What to build

The rule to drop of this revision (NUC-design-is-revised §7). `docs/CONVENTIONS.md` holds *A gRPC
error is matched by its code, never its message*, added on 2026-12-08 by 44b941c4: tonic's
`Unimplemented` of an older server carries no message, so a hint keyed to its text never showed.
Since the last design revision, on 2026-12-25, no change matched a gRPC error: the work of
one-place-per-concept changed `brood-client` (`observe_process`, the forwards' citations), and no
line it added reads a `tonic::Status`. So the entry prevented nothing in that time. The one match
in the tree, `crates/brood-client/src/forward.rs` at about line 687, already compares
`status.code()`. No ADR or criterion cites the entry.

Drop the entry, or keep it where the human expects more matches of a gRPC error, such as a later
change of the protocol that an older server answers `Unimplemented` to.

## Acceptance criteria

- [ ] Given the decision of the human, when the change lands, then `docs/CONVENTIONS.md` holds the
      entry or not, as decided, and no other file cites it.

## Read first

- Touches: `docs/CONVENTIONS.md`
- NUC-design-is-revised §7, NUC-decisions-cite-tests §2

## Blocked by

- None (can start immediately)

## Mode

with the human: the human decides each rule to drop.
