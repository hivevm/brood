# Ticket: the start preview names a relative folder by its text, without a read

## What to build

`of_folder` in `crates/brood-api/src/start_preview.rs` reads an absolute folder through
`bounded::within_folder`, as a start reads it (API-host-folder-reads-bounded §4). A relative folder
goes to `start_steps::named` without the bound, which resolves it from the working folder of
`brood serve` (`workspace::source_folder`) and so touches the host's file system unbounded. A
folder under that working folder that hangs, such as one on a network mount, holds the answer and
a thread with it. `docs/API.md` says the preview names a relative folder from that working folder,
and that `folder` is `null` for it.

The maintainer decided on 2026-12-26, in the design revision, for option (b): the preview names a
relative folder by its text alone, without a read. The options were:

- (a) it reads within the bound, as an absolute one does, and answers `504` where it does not
  answer in time;
- (b) it names the folder by its text alone, without a read, since a start refuses a relative
  folder anyway;
- (c) it answers `400`, as the start's request with a relative folder does.

Evidence: review round 1 of package A of one-place-per-concept, a lesser finding on ticket 10. The
fix bounded the absolute folder and left the relative one unbounded, which ticket 10's hand-off
keeps under *Doubts*.

## Acceptance criteria

- [ ] Given a relative `source`, when `GET /api/v1/start/preview` answers, then its `name` is the
      last part of the folder as written, its `folder` is `null`, and no read of the host's file
      system ran for it, which an API test decides with a relative folder that names a link.
- [ ] Given an absolute `source`, when the preview answers, then it answers as before, read within
      the bound.
- [ ] Given the change, when it lands, then `docs/API.md` says that the preview names a relative
      folder by its text, without a read.

## Read first

- Touches: `crates/brood-api/src/start_preview.rs`, `crates/brood-core/src/start_steps.rs`,
  `docs/API.md`, `crates/brood-api/tests/api.rs`
- API-host-folder-reads-bounded §4, ARC-workspace-paths-and-clone-targets §2, §5

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the API tests of the preview, a new one for a relative folder among them, decide the criteria;
  the review decides the line of `docs/API.md`;
- the scope is the preview of a relative folder and its line of `docs/API.md`, and a wrong result
  costs one revert;
- it touches nothing the harness ADR keeps with the human (OPS-agents-work-tickets-in-parallel §6),
  and it is one ticket under its cap of two open at once (OPS-agents-work-tickets-in-parallel §5),
  since the maintainer chose the answer;
- a wrong result shows as a test of the preview failing, or a relative folder resolved through a
  link; the old tests passing unchanged and the new one passing prove it right;
- the stop: where naming by text needs a new public function of `brood-core` beyond
  `start_steps::named`, the session leaves its state here and hands off.
