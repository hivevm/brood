# Ticket: the choices a container keeps by its labels are read in one place

## What to build

A container keeps what it was created with, and its labels record the choices of its start: the
logins (`brood.logins`), the display, the git configuration (`brood.git`), Claude Code's data
(`brood.claudeData`), and what an `appPort` exposes (`brood.exposed`). Three places read those
labels apart, one choice at a time:

- a start of an existing container, `bring_up` in `crates/brood-core/src/workspace.rs`, compares
  each asked choice with the label and names a `not-applied` phase for each, in a block per choice;
- a rebuild, `crates/brood-core/src/rebuild.rs`, carries each label over where the call names no
  option, again one block per choice;
- the web UI, `hadBy` in `crates/brood-api/web/app.js`, lists the fields a rebuild's fallback start
  takes over.

Each feature of the work since 2026-12-22 added its choice to each place by hand, and a place was
missed in review more than once:

- #112, ticket 11 of home-gh-git: must-fix, the rebuild's fallback start lost the choice of git
  (`hadBy` lacked `git`).
- #113, round 4 of the branch: must-fix, a rebuild without `--logins` kept a login withheld from
  root, and no phase said so.
- #113, round 6: must-fix, the binds of Claude Code's data were made before the refusals and for a
  running container.
- #114, round 1: `allowExposure` was kept for a start again.

[API-workspace-rebuilt-from-its-definition §5](../../adr/API-workspace-rebuilt-from-its-definition.md)
names only the logins and the display as carried over, while SEC-git-config-given-read-only §11
and OPS-claude-data-kept-per-workspace carry more.

One value of `brood-core` holds the choices a container keeps, read from its labels by one
function. A start of an existing container, a rebuild, and the list of Workspaces the web UI reads
take each choice from it. A choice added later is added to that value alone, and a test that walks
its fields decides that a start and a rebuild treat each one.

## Acceptance criteria

- [ ] Given a container with each of the labels above, when `brood-core` reads it, then one function
      returns every kept choice, and `bring_up` and the rebuild read the labels through it alone.
- [ ] Given a start that asks a choice the container lacks, for each kept choice, when it starts,
      then a phase `not-applied` names it, decided by one test that covers every field.
- [ ] Given a rebuild without an option, for each kept choice, when it runs, then the new container
      keeps the old one's choice, decided by one test that covers every field.
- [ ] Given the web UI's rebuild with a fallback start, when it starts again, then it names every
      kept choice the list of Workspaces reports, without a list of fields of its own in `app.js`.
- [ ] Given the change, when the existing tests of the labels run, then they pass unchanged, or each
      changed one names its reason.

## Read first

- Touches: `crates/brood-core/src/workspace.rs` (`bring_up`, `Plan`),
  `crates/brood-core/src/rebuild.rs`,
  `crates/brood-core/src/logins.rs`, `crates/brood-core/src/git_config.rs` (`git_of_label`),
  `crates/brood-core/src/claude_data.rs`, `crates/brood-core/src/display.rs` (`has_display`),
  `crates/brood-api/web/app.js` (`hadBy`)
- `docs/adr/ARC-workspaces-recorded-as-container-labels.md`,
  `docs/adr/API-workspace-rebuilt-from-its-definition.md`
- `docs/CONVENTIONS.md`: "A start option or refusal has a test per source"

## Blocked by

- None (can start immediately)

## Mode

with the human: whether API-workspace-rebuilt-from-its-definition §5 is superseded to name every
kept choice, or left to the next normalization, is the human's to decide.
