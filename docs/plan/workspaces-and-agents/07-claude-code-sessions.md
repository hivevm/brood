# Ticket: Brood starts Claude Code in a Workspace, interactively or headless

## What to build

`brood claude` starts Claude Code in the current Workspace in a terminal of the Brood Server.
`brood claude -p "<prompt>"` runs it headless and prints its result. `brood up --isolate-claude`
gives a Workspace a configuration directory of its own, and `brood ls` shows which Workspaces
share the host's.

## Acceptance criteria

- [ ] Given a Workspace with Claude Code installed, when the user runs `brood claude`, then
  Claude Code opens interactively in the terminal.
- [ ] Given a Workspace with Claude Code installed, when the user runs `brood claude -p "<prompt>"`,
  then Brood prints the headless result and exits with Claude Code's status.
- [ ] Given a Workspace started with `--isolate-claude`, when its mounts are inspected, then no
  file of the host's `~/.claude` is reachable in it.
- [ ] Given a Workspace started without it, when its mounts are inspected, then they are the ones
  its definition makes.

Tested by: an integration test checks both mount cases; the headless run is tested with a stub of
the `claude` command.

## Read first

- Touches: `crates/brood-core/`, `crates/brood-cli/`
- G-8 of the specification.
- The ADR SEC-claude-config-shared-by-default.

## Blocked by

- docs/plan/workspaces-and-agents/03-server-terminal.md
- docs/plan/workspaces-and-agents/04-server-files-processes.md
- docs/plan/workspaces-and-agents/05-up-ls-use.md

## Mode

with the human: it decides the mounts of credentials into a Workspace, which
OPS-agents-work-tickets-in-parallel never works unattended.
