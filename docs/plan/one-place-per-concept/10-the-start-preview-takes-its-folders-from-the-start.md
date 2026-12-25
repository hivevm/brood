# Ticket: the start preview takes its folders from the function a start takes them from

## What to build

The start preview of `crates/brood-api/src/start_preview.rs` names the folder a start would
record. It composes that folder itself:

- for a Git URL into a host folder, `clone_into`, `git::host_parent`, and the repository's name,
  as the start does through `settings.rs` and `git.rs`;
- for a local folder, `workspace::source_folder` and `name_of_folder`, as `plan_folder` does in
  `workspace.rs`.

So the two agree only while both sides are kept in step by hand. One function of `brood-core`,
beside the steps before a start of ticket 09, names the folder and the name of a start from its
request, and both the start and the preview call it. The page keeps no path rule of its own:
`app.js` still cuts a trailing slash as a fallback (about line 945).

Evidence: three fixes of the design revision of 2026-12-25 were each a preview that named another
folder than the start recorded: 431d64a4, 97074bff, and 97495457.

## Acceptance criteria

- [ ] Given a start of a local folder, of a Git URL into the volume, and of a Git URL into a host
      folder, each through a symbolic link, when the preview and the start run on one request,
      then the preview names the folder the start records, by a test per source.
- [ ] Given `start_preview.rs`, when the change lands, then it calls no path function of
      `brood-core` besides that one.
- [ ] Given the page's tests of the pairing of a start, when they run, then they pass unchanged.

## Read first

- Touches: `crates/brood-api/src/start_preview.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-core/src/git.rs`, `crates/brood-core/src/settings.rs`, `crates/brood-api/web/app.js`
- ARC-workspace-paths-and-clone-targets, ARC-start-steps-in-one-place, API-host-folder-reads-bounded
  (the preview's reads stay bounded); `docs/CONVENTIONS.md`, the entry on a test per source

## Blocked by

- docs/plan/one-place-per-concept/09-the-steps-before-a-start-stand-once-in-core.md

## Mode

with the human: the function crosses the interface of `brood-core` that the API and the CLI share.
