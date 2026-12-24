# Ticket: a check that a page test navigates by the browser, never from an evaluated script

## What to build

A check, run by `scripts/check-all.sh` or as a test of the suite, that fails where a page test of
`crates/brood-api/tests/page/` navigates from a script it evaluates, such as `location.reload()`,
`location.href =`, `location.assign(`, or `location.replace(`. A navigation inside the script that
`Runtime.evaluate` runs leaves the question to the browser in a page that goes away, and the test
fails now and then. `Page::reload` and `Page::open` navigate by the browser and wait for the load.

Evidence: commit 45ec8395 of patch 0.10.2. Two page tests reloaded from an evaluated script, and
one of them failed once under a full run.

## Acceptance criteria

- [ ] Given a page test that evaluates `location.reload()`, when the check runs, then it fails and
      names the file and the line.
- [ ] Given the page tests as they stand, when the check runs, then it passes.
- [ ] Given the check's cases, when its self-test runs, then each case above is a row of its
      table, as `docs/CONVENTIONS.md` asks of a check.

## Read first

- Touches: `crates/brood-api/tests/page/mod.rs`, `scripts/check-all.sh` or a test beside the page
  tests
- `docs/CONVENTIONS.md`, the entry on a check's cases; `Page::reload` in
  `crates/brood-api/tests/page/mod.rs`

## Blocked by

- None (can start immediately)

## Mode

with the human: where a project check lives, in a script the runner calls or in the suite, is a
choice of the human's, and a script beside the template's ones is outside what the template
ships.
