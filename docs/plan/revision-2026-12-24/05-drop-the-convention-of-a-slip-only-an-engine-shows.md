# Ticket: drop the convention that a slip only an engine shows costs a round of CI

## What to build

The design revision of patch 0.10.2 proposes to drop the entry "A slip only an engine shows costs a
round of CI" of `docs/CONVENTIONS.md`, as NUC-design-is-revised §7 asks of each revision. The entry
states no judgement call of its own. It asks to read "the entries above that name them" before a
push. The entries it points at say the same where it matters: "A change to what a stream sends
first searches every reader of it" names the engine tests the Dev Container does not run, and
"Engine tests share one engine" names CI. No hand-off since the revision of 2026-12-23 cites it,
and no ADR or criterion cites it.

The human decides. Where the human keeps it, this file is deleted with the reason in the commit.

## Acceptance criteria

- [ ] Given the human's decision to drop it, when the change lands, then `docs/CONVENTIONS.md` no
      longer holds the entry, and no other file cites its wording.
- [ ] Given the human's decision to keep it, when the change lands, then this file is deleted and
      the commit says why.

## Read first

- Touches: `docs/CONVENTIONS.md`
- NUC-design-is-revised §7

## Blocked by

- None (can start immediately)

## Mode

with the human: the human decides each rule to drop (NUC-design-is-revised §7).
