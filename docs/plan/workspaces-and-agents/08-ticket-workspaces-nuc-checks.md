# Ticket: A Ticket Workspace per NUC ticket, with its nuc checks

## What to build

`brood ticket <repo> <ticket>` starts a Ticket Workspace named `<repo>--<ticket>` from a checkout
of the ticket's branch in the volume `dc-projects`. `brood check` runs the checks of the current
Workspace with `nuc` and reports each check's result.

## Acceptance criteria

- [ ] Given a NUC project with the ticket `docs/plan/<spec>/<NN>-<slug>.md`, when the user runs
  `brood ticket <repo> <NN>-<slug>`, then a Workspace named `<repo>--<NN>-<slug>` runs on the
  branch `ticket/<spec>/<NN>-<slug>`.
- [ ] Given two Ticket Workspaces of one repository, when both run, then each has a path of its
  own, and `brood ls` shows both.
- [ ] Given a Ticket Workspace, when the user runs `brood check`, then Brood prints the result of
  each check and exits non-zero when one fails.
- [ ] Given a Dev Container without NUC, when the user runs `brood check`, then Brood says that
  `nuc` is missing and exits non-zero.

Tested by: an integration test starts two Ticket Workspaces of a fixture NUC project on the runner.

## Read first

- Touches: `crates/brood-core/`, `crates/brood-cli/`
- G-9, G-10 of the specification. Glossary: Ticket Workspace.
- The ADR ARC-workspace-paths-and-clone-targets, clause 3, and NUC-large-work-is-planned §4 on the
  branch of a ticket.

## Blocked by

- docs/plan/workspaces-and-agents/04-server-files-processes.md
- docs/plan/workspaces-and-agents/06-remote-repos-volume.md

## Mode

with the human: whether a ticket's checkout is a clone or a git worktree in the volume is a
decision the ticket takes with the maintainer.
