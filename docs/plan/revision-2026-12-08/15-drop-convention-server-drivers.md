# Ticket: Drop or keep the convention *The Brood Server builds only the drivers its mode needs*

## What to build

The design revision of 2026-12-08 found that this entry of `docs/CONVENTIONS.md` prevented
nothing in the work since 2026-12-07, and no ADR or criterion cites it:
*The Brood Server builds only the drivers its mode needs*.
The server's `main` changed four lines in scope, so the entry had nothing to prevent. It
explains why a driver enabled where no mode needs it opens sockets Q-5 counts; Q-5 does
not cite it. Recommendation: keep it as the reason behind Q-5's measure, or move its why
into the comment of `main`.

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
