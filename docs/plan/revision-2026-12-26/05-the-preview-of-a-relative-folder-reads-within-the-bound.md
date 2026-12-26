# Ticket: the start preview of a relative folder reads within the bound, or not at all

## What to build

`of_folder` in `crates/brood-api/src/start_preview.rs` reads an absolute folder through
`bounded::within_folder`, as a start reads it (API-host-folder-reads-bounded §4). A relative folder
goes to `start_steps::named` without the bound, which resolves it from the working folder of
`brood serve` (`workspace::source_folder`) and so touches the host's file system unbounded. A
folder under that working folder that hangs, such as one on a network mount, holds the answer and
a thread with it. `docs/API.md` says the preview names a relative folder from that working folder,
and that `folder` is `null` for it.

The preview of a relative folder does one of these, as the human decides:

- (a) it reads within the bound, as an absolute one does, and answers `504` where it does not
  answer in time;
- (b) it names the folder by its text alone, without a read, since a start refuses a relative
  folder anyway;
- (c) it answers `400`, as the start's request with a relative folder does.

Evidence: review round 1 of package A of one-place-per-concept, a lesser finding on ticket 10. The
fix bounded the absolute folder and left the relative one unbounded, which ticket 10's hand-off
keeps under *Doubts*.

## Acceptance criteria

- [ ] Given a relative `source`, when `GET /api/v1/start/preview` answers, then it answers as the
      human decided, and an API test decides it.
- [ ] Given the change, when it lands, then `docs/API.md` says what the preview answers for a
      relative folder.

## Read first

- Touches: `crates/brood-api/src/start_preview.rs`, `crates/brood-core/src/start_steps.rs`,
  `docs/API.md`, `crates/brood-api/tests/api.rs`
- API-host-folder-reads-bounded §4, ARC-workspace-paths-and-clone-targets §2, §5

## Blocked by

- None (can start immediately)

## Mode

with the human: the answer of the API to a relative folder is the human's choice, and option (c)
changes what an API client meets.
