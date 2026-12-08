# Ticket: The tasks and launch configurations read only what their ADR names

## What to build

`crates/brood-devcontainer/src/vscode.rs` reads what API-vscode-tasks-and-launch-run §4 and
API-vscode-tasks-and-launch-run §6 do not name: the variables `${workspaceRoot}` and `${/}`, and the
launch types `pwa-chrome` and `pwa-msedge`. The ADR decides the subset; the code grew past it.

The human decides: a superseding ADR that names them, or the code refuses them as the ADR reads.

## Acceptance criteria

- [ ] Given the human's choice, when it lands, then each variable and type the code reads is one the
  ADR names, and a test reads each.
- [ ] Given a variable or type the ADR does not name, then the code refuses it by name.

## Read first

- Touches: `crates/brood-devcontainer/src/vscode.rs`, `docs/adr/`
- API-vscode-tasks-and-launch-run.

## Blocked by

- None (can start immediately)

## Mode

with the human: whether the subset grows is a decision, and `docs/adr/` is kept with the
maintainer.
