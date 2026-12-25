# Ticket: one place for the volume of a Workspace's own, of git and of Claude Code's data

## What to build

Brood keeps two volumes of a Workspace's own, `brood-git-<name>` and `brood-claude-<name>`. Each
carries the label `brood.source`, and a start refuses one without it as none of Brood's. The code
that names such a volume, gives it its labels, tells Brood's own from a foreign one, and removes it
stands twice: `volume_of`, `has_own_volume`, and `remove_own_volume` in
`crates/brood-core/src/git_config.rs` (about lines 562 to 647) copy those of
`crates/brood-core/src/claude_data.rs` (about lines 307 to 375). Only the prefix of the name and the
check of the source label differ. The two copies already lean on each other: the git volume takes
`claude_data::volume_labels`, in the step `replace` of `create` in `workspace.rs` and in a test of
`git_config.rs`.

One module of `brood-core` holds a volume of a Workspace's own by its kind, and both callers use
it. The behaviour stays as it is.

Evidence: 9f7f9a6b. A rebuild's trial create made the volume of Claude Code's data without its
label: the fault that f4393a7d had avoided for the volume of git, which it introduced, and filed
for the volume of Claude Code's data. The second volume needed its own backlog entry and its own
fix.

## Acceptance criteria

- [ ] Given the tests of both volumes as they stand, when the change lands, then they pass
      unchanged, or each test it changes names why.
- [ ] Given a volume of either kind without the label `brood.source`, when a start or a rebuild
      meets it, then it is refused as before, by one function for both kinds.
- [ ] Given a rebuild, when its step `replace` makes the volumes before the trial, then it makes
      each kind the Workspace mounts through that one module.

## Read first

- Touches: `crates/brood-core/src/git_config.rs`, `crates/brood-core/src/claude_data.rs`,
  `crates/brood-core/src/workspace.rs`
- SEC-git-config-in-a-volume §5 and §6, OPS-claude-data-kept-per-workspace §3 and §8;
  `docs/CONVENTIONS.md`, the entry on a start option per source

## Blocked by

- None (can start immediately)

## Mode

with the human: the module's name is a choice of shape no ADR decides; the removal moves in
ticket 08.
