# Ticket: drop the convention that a name unique per run comes from `mktemp`

## What to build

The rule to drop of this revision (NUC-design-is-revised §7). `docs/CONVENTIONS.md` holds *A name
unique per run comes from `mktemp`, never from `$$`*, added on 2026-12-08. Since then, the
project's own shell, `scripts/check-integration.sh`, made no name unique per run, and its tests
are Rust, which take their folders from the test's scratch. The `$$` of the template's scripts names
a running process, as a lock's holder, and no name unique per run, so the entry guards none of
them. No ADR or criterion cites it.

Drop the entry, or keep it where the human knows of a script it still guards.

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
