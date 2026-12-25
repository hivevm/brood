# Ticket: one path module resolves a host path by the kernel's rule

## What to build

The ADR of ticket 05 decides one rule for a host path. One module of `brood-core` holds it:
`resolved`, `unfollowed`, `create_missing`, and `create_missing_files` leave `claude.rs`,
`git::host_parent` uses the same rule, and `brood-core`'s lexical cleaners, `lib::mount_target`
and its uses of `brood_devcontainer::normal` as a path helper, go through the module under names
that say what they clean. `brood-devcontainer` is left as it is. Its reads go within
the budget of API-host-folder-reads-bounded.

## Acceptance criteria

- [ ] Given `<folder>/l/..` with `l` a link, when the home's rule, a clone target, and the start
      preview each judge it, then all three name the folder the kernel resolves, by one table of
      cases.
- [ ] Given the tests of the home's rule and of a clone into a host folder, when the change lands,
      then they pass unchanged, or each changed test names the case the rule moves.
- [ ] Given `claude.rs`, when the change lands, then it holds no general path helper.

## Read first

- Touches: `crates/brood-core/src/claude.rs`, `crates/brood-core/src/git.rs`,
  `crates/brood-api/src/start_preview.rs`,
  `crates/brood-core/src/home.rs`, `crates/brood-core/src/lib.rs`, and the callers of `resolved`
- The ADR of ticket 05; API-host-folder-reads-bounded; the hand-off of ticket 01

## Blocked by

- docs/plan/one-place-per-concept/05-propose-one-rule-for-a-host-path.md
- docs/plan/one-place-per-concept/10-the-start-preview-takes-its-folders-from-the-start.md
- docs/plan/one-place-per-concept/11-the-hosts-folders-are-worked-out-once.md

## Mode

with the human: a rule of security moves (SEC-home-reached-by-named-folders).
