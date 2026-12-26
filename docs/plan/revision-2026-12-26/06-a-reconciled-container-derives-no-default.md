# Ticket: `Reconciled` derives no `Default`, and the module `phases` names `start_steps`

## What to build

Two lesser findings that the reviews of one-place-per-concept left in the code:

- `Reconciled` in `crates/brood-core/src/workspace.rs` (about line 1403) derives `Default`, which no
  caller and no test uses: `reconcile` builds it whole, and the tests take the rest by `..want`. A
  default value of what an existing
  container keeps, such as `display: false` and no logins, reads as a valid record and could stand
  in for one read from the labels. The derive goes.
- The module comment of `crates/brood-core/src/phases.rs` says `workspace`, `build`, `features`,
  `display`, and `rebuild` share it. `start_steps` takes `Progress` from it too, which
  `docs/ARCHITECTURE.md` now says. The comment says the same (*A rule changes everywhere it is
  stated*, `docs/CONVENTIONS.md`).

Evidence: round 2 of the review of the whole branch of one-place-per-concept, at 41f62b56, named
the derive among its lesser findings, left for a later change (the branch's hand-off, *Doubts*).
The design revision of 2026-12-26 found the comment as it corrected `docs/ARCHITECTURE.md`.

## Acceptance criteria

- [ ] Given `Reconciled` without `Default`, when `cargo check --workspace --all-targets` runs, then
      it passes, and the tests of `brood-core` pass unchanged.
- [ ] Given the module comment of `phases.rs`, when it is read beside `docs/ARCHITECTURE.md`, then
      both name the same modules.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/phases.rs`
- ARC-crates-with-local-api; `docs/ARCHITECTURE.md`, the paragraph of `brood-core`

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the compiler and the existing tests of `brood-core` decide the criteria; the review decides the
  comment's wording;
- the scope is two files, and a wrong result costs one revert;
- it touches nothing the harness ADR keeps with the human (OPS-agents-work-tickets-in-parallel §6),
  and it is one ticket under its cap of two open at once (OPS-agents-work-tickets-in-parallel §5);
- a wrong result fails to compile or fails a test; the suite passing unchanged proves it right;
- the stop: where a caller needs the default after all, the session leaves the derive, says why
  here, and hands off.
