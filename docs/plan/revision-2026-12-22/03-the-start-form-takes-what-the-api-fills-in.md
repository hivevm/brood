# Ticket: the start form shows what the API fills in, and works out none of it itself

## What to build

The start form of the page works out again what `brood-core` decides for a start:

- the folder to clone into that the setting `start.cloneInto` fills in (`app.js`, near the
  `filledIn` value), which `Kept::start` of `crates/brood-core/src/settings.rs` decides;
- whether the source is a Git URL (`isUrl` in `app.js`: anything that does not start with `/`, `~`,
  or `.`), which `git::is_url` of `crates/brood-core/src/git.rs` decides differently (a scheme, or
  `user@host:path`): `foo` is a URL to the page and a folder to the core.


[API-ui-through-local-http-api §1](../../adr/API-ui-through-local-http-api.md) says that whatever
a UI shows, the API offers to any other client. The design revision of 2026-12-22 found evidence
for the first: fixes 7804aef and f950665, after the review finding "the start form passed the
setting's folder off as the user's own" (hand-off dc8a046, round 2). The second is a defect
today.

The API answers what a start of a given source would take: whether it is a Git URL, and the
folder it clones into and whether a setting filled it in. The form shows that answer and computes
neither.

It waits for ticket 02, since both change `begin()` and the start request.

## Acceptance criteria

- [ ] Given the source `foo`, when the form asks the API, then the answer says it is a folder, as
      `brood up foo` takes it, and the form offers no clone.
- [ ] Given a Git URL and the setting `start.cloneInto`, when the form asks the API, then the answer
      names that folder as filled in by the setting, and a page test sees the form start without
      `into`, as today.
- [ ] Given the change, when `app.js` is searched, then it neither tells a URL from a
      folder nor fills in the folder a setting names.

## Read first

- Touches: `crates/brood-api/web/app.js`, `crates/brood-api/src/lib.rs` (the start request),
  `crates/brood-core/src/git.rs`, `crates/brood-core/src/settings.rs`, `docs/API.md`
- [API-ui-through-local-http-api §1](../../adr/API-ui-through-local-http-api.md),
  [ARC-workspace-paths-and-clone-targets §5](../../adr/ARC-workspace-paths-and-clone-targets.md)

## Blocked by

- docs/plan/revision-2026-12-22/02-a-refused-start-names-its-kind.md

## Mode

with the human: a new endpoint or field of the API, and `docs/API.md` with it.
