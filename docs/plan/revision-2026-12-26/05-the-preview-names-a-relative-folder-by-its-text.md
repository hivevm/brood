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

## Where it stands

The session of 2026-12-26 stopped here. Naming a relative folder by its text needs more of
`brood-core` than `start_steps::named` gives today, and the ticket's stop applies:

- `start_steps::named(Source::Folder(..))` must keep reading a relative folder, since the start
  plans by it (`workspace.rs`, the function after `plan_folder_within`), and `brood up foo` takes
  `foo` from the working folder.
- The preview may not name the folder itself: the structural test
  `the_start_preview_names_a_folder_by_the_function_the_start_names_it_by` in
  `crates/brood-cli/tests/steps_in_core.rs` fails where `start_preview.rs` names
  `name_of_folder(`, `source_folder(`, `host_parent(`, or `repo_name(`
  (ARC-workspace-paths-and-clone-targets §2, §5). A preview that called
  `workspace::name_of_folder` passed every other test and failed this one.

The choices the session sees, each for the maintainer to pick:

- (1) a new variant of `start_steps::Source`, such as `Source::Text(&Path)`, that `named` names by
  its last part alone, without a read; no new function, but a new public shape of `named`'s input;
- (2) a new public function of `start_steps` that names a folder by its text;
- (3) the structural test lets `start_preview.rs` call `name_of_folder` for a relative folder,
  which moves the rule of ARC-workspace-paths-and-clone-targets §5 and needs its review.

The test for the first criterion is ready, and was seen to fail before the change: under the
current code its answer is `"name": "real-folder"`, the target's name, for the relative path of a
link named `link-to-it`. It is `a_preview_names_a_relative_folder_by_its_text_without_a_read` in
`crates/brood-api/tests/api.rs`: a link under the scratch folder to `real-folder`, given as a
relative path from the test's working folder (`../` once per component of it), expects `name`
`link-to-it` and `folder` `null`. The line of `docs/API.md` reads: "A relative folder, which a
start refuses, is named by its text alone, without a read of the host: its name is its last part
as written."
