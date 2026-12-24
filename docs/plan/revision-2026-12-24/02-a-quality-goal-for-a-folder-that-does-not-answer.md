# Ticket: a drafted quality goal for a host folder that does not answer

## What to build

A drafted change of `docs/SPECIFICATION.md`, for the human to land or drop. Patch 0.10.2 served
G-3, G-4, and G-10 with a property none of them names: no host folder that does not answer holds
a start, the start preview, or the listing of the host's folders for good, and `brood serve`
keeps few threads for such reads. Tests now decide it, with a folder a test holds. The
specification says that a property a test can decide is restated as a `Q-n`. No criterion says
this one, so the tests cite ADRs alone.

The draft, as a new quality goal after Q-5:

> **Q-6** — Robustness against a host folder that does not answer: a start, a rebuild, a clone
> into a host folder, the start preview, and the listing of the host's folders give up a folder
> that does not answer within 10 seconds, and `brood serve` runs at most 16 reads of folders at
> once. Measured by the tests of `crates/brood-core/src/bounded.rs` and of
> `crates/brood-api/tests/api.rs` that hold the read of a folder.

The quality goals are in priority order; the human places it. Where the human takes it, the tests
of the bound cite `Q-6` as well, and the proposed API-host-folder-reads-bounded weighs its
*Consequences* against it. It moves no accepted ADR.

## Acceptance criteria

- [ ] Given the draft, when the human decides, then `docs/SPECIFICATION.md` holds the goal in the
      human's words, or the human drops it and this file is deleted.
- [ ] Given the goal is taken, when the change lands, then the tests it names cite it with
      `Verifies:`, and `scripts/check-all.sh` passes.

## Read first

- Touches: `docs/SPECIFICATION.md`, `crates/brood-core/src/bounded.rs`,
  `crates/brood-api/tests/api.rs`
- `docs/SPECIFICATION.md`, *Quality Goals*; `docs/adr/API-host-folder-reads-bounded.md`

## Blocked by

- None (can start immediately)

## Mode

with the human: the specification is the human's (NUC-documents-are-fixed §2).
