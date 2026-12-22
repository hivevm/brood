# Ticket: drop the convention that a name unique per run comes from mktemp

## What to build

The design revision of 2026-12-22 proposed to drop the entry "A name unique per run comes from
`mktemp`, never from `$$`" of `docs/CONVENTIONS.md`, and the maintainer decided so on 2026-12-22
(NUC-design-is-revised §7). Since 2026-12-08 only a take-up of the template's release touched a
script that names a file per run, so the entry prevented nothing in that time.

The entry goes, and so does every place that states or cites it.

## Acceptance criteria

- [ ] Given `docs/CONVENTIONS.md`, when the ticket closes, then the entry is gone.
- [ ] Given the tree, when it is searched for the entry's wording and for a citation of it, then
      none is left, and no ADR or criterion cited it (NUC-decisions-cite-tests §2).

## Read first

- Touches: `docs/CONVENTIONS.md`
- [NUC-documents-are-fixed §6](../../adr/NUC-documents-are-fixed.md)

## Blocked by

- None (can start immediately)

## Mode

unattended, under NUC-large-work-is-planned §10: the maintainer decided the drop, and the session
stops and hands off where an ADR or a criterion cites the entry.
