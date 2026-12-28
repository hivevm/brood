# Ticket: drop the convention that a self-test decides by what it sees

## What to build

A rule to drop of this revision (NUC-design-is-revised §7). `docs/CONVENTIONS.md` holds *A
self-test decides by what it sees, never by the clock*: a case asserts an output, a file, or a
process, since a case timed in seconds breaks on a loaded runner (hivevm/nuc#78). The entry came
with the take-up of template release v0.13.3 (dff6a107), for the template's self-tests, which
Brood still carries under `.github/scripts/` and `.agents/skills/normalize/`.

Two reasons to drop it:

- It prevented nothing since the design revision of 2026-12-25: none of the self-tests the
  project runs (`scripts/test-*.sh`, `.github/scripts/test-*.sh`,
  `.agents/skills/normalize/test-remap.sh`) times a case, and no review in scope found one that
  did. No ADR or criterion cites the entry.
- A newer entry makes it needless. *A test waits for the state it reads next, never for a time*
  states the same rule for every test, a self-test included, and gained its check `wait::check`
  for the API tests since that revision (ce9aa44f).

Drop the entry, or fold its one example into the newer entry where the human wants the self-tests
named there.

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
