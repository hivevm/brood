# Ticket: drop the convention that a gRPC error is matched by its code

## What to build

The design revision of 2026-12-23 proposes to drop the entry "A gRPC error is matched by its code,
never its message" of `docs/CONVENTIONS.md` (NUC-design-is-revised §7). The human decides.

- The entry came with the revision of 2026-12-08, from one hint of `brood-client` keyed to the
  text of tonic's `Unimplemented`.
- Since then, four places match a gRPC error, all in `brood-client`: `forward.rs` by
  `tonic::Code::Unimplemented`, and `is_not_found`, `fell_behind`, and `is_taken` of `lib.rs` by
  their codes; `is_taken` also compares the message with `brood_proto::TAKEN`. No change since
  2026-12-22 added or changed a match of a gRPC error, so the entry prevented nothing in that time.
- No ADR and no criterion cites it.

What speaks for keeping it: the protocol of the Brood Server grows by version, and an older server
answers `Unimplemented` again with each new call. The human weighs that against the cost of an
entry every session reads.

## Acceptance criteria

- [ ] Given the human decided to drop it, when the ticket closes, then the entry is gone from
      `docs/CONVENTIONS.md`. Given the human decided to keep it, this file is deleted and the
      hand-off names why.
- [ ] Given the tree, when it is searched for the entry's wording and for a citation of it, then
      none is left, and no ADR or criterion cited it (NUC-decisions-cite-tests §2).

## Read first

- Touches: `docs/CONVENTIONS.md`
- [NUC-documents-are-fixed §6](../../adr/NUC-documents-are-fixed.md),
  [NUC-design-is-revised §7](../../adr/NUC-design-is-revised.md)

## Blocked by

- None (can start immediately)

## Mode

with the human: the human decides the drop.
