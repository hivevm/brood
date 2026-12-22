# Ticket: the start form shows what the API fills in, and works out none of it itself

## What to build

The start form of the page works out again what `brood-core` decides for a start:

- the folder to clone into that the setting `start.cloneInto` fills in (`app.js`, near the
  `filledIn` value), which `Kept::start` of `crates/brood-core/src/settings.rs` decides;
- whether the source is a Git URL (`isUrl` in `app.js`: anything that does not start with `/`, `~`,
  or `.`), which `git::is_url` of `crates/brood-core/src/git.rs` decides differently (a scheme, or
  `user@host:path`): `foo` is a URL to the page and a folder to the core;
- the name of the clone's folder, which `git::repo_name` decides;
- the login sources of the settings (`loginSources` in `web/settings.js`), which `Logins::parse`
  of `crates/brood-core/src/profiles.rs` decides.

[API-ui-through-local-http-api §1](../../adr/API-ui-through-local-http-api.md) says that whatever
a UI shows, the API offers to any other client. The design revision of 2026-12-22 found evidence
for the first: fixes 7804aef and f950665, after the review finding "the start form passed the
setting's folder off as the user's own" (hand-off dc8a046, round 2). It found none yet for the
others, which are the same concept and diverge today.

The API answers what a start of a given source would take: whether it is a Git URL, the folder it
clones into and whether a setting filled it in, and the Workspace's name and source. The form shows
that answer and computes none of it.

It waits for ticket 02, since both change `begin()` and the start request.

## Acceptance criteria

- [ ] Given the source `foo`, when the form asks the API, then the answer says it is a folder, as
      `brood up foo` takes it, and the form offers no clone.
- [ ] Given a Git URL and the setting `start.cloneInto`, when the form asks the API, then the answer
      names that folder as filled in by the setting, and a page test sees the form start without
      `into`, as today.
- [ ] Given a Git URL of the form `user@host:org/repo.git`, when the form asks, then the answer
      names the Workspace `repo` and its source as `brood up` would.
- [ ] Given the change, when `app.js` and `settings.js` are searched, then neither tells a URL from
      a folder, names a clone's folder, or parses a choice of logins.

## Read first

- Touches: `crates/brood-api/web/app.js`, `crates/brood-api/web/settings.js`,
  `crates/brood-api/src/lib.rs` (the start request), `crates/brood-core/src/git.rs`,
  `crates/brood-core/src/settings.rs`, `crates/brood-core/src/profiles.rs`, `docs/API.md`
- [API-ui-through-local-http-api §1](../../adr/API-ui-through-local-http-api.md),
  [ARC-workspace-paths-and-clone-targets §5](../../adr/ARC-workspace-paths-and-clone-targets.md)

## Blocked by

- docs/plan/revision-2026-12-22/02-a-refused-start-names-its-kind.md

## Mode

with the human: a new endpoint or field of the API, and `docs/API.md` with it.
