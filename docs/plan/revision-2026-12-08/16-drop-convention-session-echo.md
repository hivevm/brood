# Ticket: Drop or keep the convention *A test that types into a Session reads the echo before it detaches*

## What to build

The design revision of 2026-12-08 found that this entry of `docs/CONVENTIONS.md` prevented
nothing in the work since 2026-12-07, and no ADR or criterion cites it:
*A test that types into a Session reads the echo before it detaches*.
No test in scope typed into a Session before a detach.

The human decides: the entry goes, or it stays with the reason it is kept.

## Acceptance criteria

- [ ] Given the human's choice, then the entry is gone or stays, and `scripts/check-docs.sh`
  passes.

## Read first

- Touches: `docs/CONVENTIONS.md`

## Blocked by

- None (can start immediately)

## Mode

with the human: whether a convention still earns its place is the human's call.
