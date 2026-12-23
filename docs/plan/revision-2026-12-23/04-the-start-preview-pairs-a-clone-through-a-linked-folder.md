# Ticket: the start's preview pairs a clone with its Workspace through a linked folder

## What to build

`GET /api/v1/start/preview` in `crates/brood-api/src/start_preview.rs` tells the start form the
folder a Git URL clones into and the Workspace's folder, so that the form pairs a start with the
Workspace it makes (ticket 03 of the revision of 2026-12-22). It takes `into` as the caller wrote
it and follows no symbolic link. A start itself resolves the folder. So on a host whose `/home`
is a link to `/var/home`, as on Fedora's atomic desktops, the folder the preview names differs from
the one the Workspace records, and the page cannot pair them.

The review of that ticket found it in its round 2 and left it as a follow-up. The hand-off of #106
(8261b15f, *Follow-ups, for the maintainer to file*) names it, older than that change. Nobody filed
it.

The preview resolves `into` and the clone folder as the start does, by the same function of
`brood-core`, so that both name one path.

## Acceptance criteria

- [ ] Given a folder `into` reached through a symbolic link, when the preview is asked, then the
      folder it names is the one a start with that `into` records for its Workspace, decided by an
      API test with a linked stand-in folder.
- [ ] Given `into` that does not exist yet, when the preview is asked, then it answers as today.
- [ ] Given the change, when `crates/brood-api/src/start_preview.rs` is read, then it resolves the
      folder through `brood-core`, and works out no path rule of its own
      (API-ui-through-local-http-api §1).

## Read first

- Touches: `crates/brood-api/src/start_preview.rs`, `crates/brood-core/src/settings.rs`
  (`clone_into`), `crates/brood-core/src/workspace.rs`, `crates/brood-api/tests/api.rs`
- `docs/adr/ARC-workspace-paths-and-clone-targets.md`, `docs/adr/API-ui-through-local-http-api.md`

## Blocked by

- None (can start immediately)

## Mode

with the human: where `into` lies under a link that a start resolves differently from the
preview, which of the two paths the page shows is the human's to say.
