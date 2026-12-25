# Ticket: what each engine binds for a mount source with `..` after a link

## What to build

The home's rule judges a mount source by `claude::resolved`, which drops `..` by its text and then
resolves links. The engine gets the source as written. Where the folder of the Workspace holds a
link `l` into the home, a source `<folder>/l/..` is judged as the Workspace's folder, which passes.
The engine binds what the host resolves. Where it follows the link first, it binds the parent of
the link's target, inside the home, and the rule of SEC-home-reached-by-named-folders is passed by.
A Git URL's clone can carry such a link.

An engine test, for Docker and for rootful and rootless Podman as CI runs them, starts a Workspace
whose Definition mounts `<folder>/l/..` with `l` a link to a folder in a scratch home. It reads in
the container which folder is bound. Where an engine binds the link's side, the ticket fixes the
home's rule to judge the path the kernel resolves, at once and with a regression test, before
ticket 05. The fix changes the home's rule alone; `resolved` keeps its other callers until ticket
12. The finding goes into the ticket's hand-off for ticket 05.

## Acceptance criteria

- [ ] Given a Definition that mounts `<folder>/l/..`, with `l` a link into the home, when a start
      runs on each engine of CI, then the test records which folder the container sees.
- [ ] Given an engine that binds the folder in the home, when a start runs, then Brood refuses the
      mount by the home's rule, and a test fails before the fix and passes after it.
- [ ] Given the engines' results, when the ticket hands off, then the hand-off names what each
      engine bound.

## Read first

- Touches: `crates/brood-core/src/home.rs`, `crates/brood-core/src/claude.rs`,
  `crates/brood-cli/tests/workspaces.rs` (the engine tests)
- SEC-home-reached-by-named-folders §1 and §2, SEC-url-sources-read-within-clone; the test pattern
  of `docs/ARCHITECTURE.md` on engine tests; `docs/CONVENTIONS.md`, *Engine tests share one engine*

## Blocked by

- None (can start immediately)

## Mode

with the human: a possible way around a rule of security, decided in CI alone, since the Dev
Container has no engine.
