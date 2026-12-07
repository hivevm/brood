# Ticket: A check that each phase is named where it is shown

## What to build

`brood up` and the API's start report phases by their key. Two places name each key for a
reader: the table of `docs/API.md` and `phaseNames` in the UI's `app.js`. A phase added in code
was missing from both: `building` and `host-network` reached the UI as raw keys, which the first
review of #39 found, and the table of `docs/API.md`, which this revision found.

A test of `brood-api` lists every key of `Phase` and fails where `app.js` or `docs/API.md` lacks
one, naming it.

## Acceptance criteria

- [ ] Given a key of `Phase` that `phaseNames` in `app.js` lacks, when the tests run, then a test
  fails naming the key and the file.
- [ ] Given a key the table of `docs/API.md` lacks, then the same test fails naming it.
- [ ] Given both name every key, then the test passes; it passes on the tree as it is.
- [ ] Given a new variant of `Phase`, then the list the test checks cannot miss it: an exhaustive
  `match` or a list the compiler checks.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-api/tests/`,
  `crates/brood-api/web/app.js`, `docs/API.md`
- API-ui-through-local-http-api.
- Golden path: the tests of `crates/brood-api/tests/api.rs` that read the served page.
- Seam: a plain test reading the two files.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- Decided by test: the test itself, made to fail once by removing a key, then restored.
- Isolated: one test, and at most one helper in `workspace.rs` listing the keys; a wrong result
  costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red check, reverted by its commit; the failing run with a key removed
  proves it right.
- Stop: after three attempts at a criterion that stays red, the session leaves its state here and
  hands off.
