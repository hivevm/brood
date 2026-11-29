# Ticket: The UI shows every Workspace and switches between them

## What to build

A first UI: a list of the Workspaces with name, source, and state, and for the one selected a
terminal through its Brood Server. It drives the Workspaces through the same core and client as
the CLI. Its technology is decided by a proposed ADR before the work starts.

## Acceptance criteria

- [ ] Given two running Workspaces, when the user opens the UI, then both appear with name,
  source, and state.
- [ ] Given the UI, when the user selects a Workspace, then a terminal of that Workspace opens and
  takes input.
- [ ] Given the UI, when a Workspace stops outside Brood, then its state in the list changes
  within 5 seconds.

Tested by: a test drives the UI's model without a window, and an integration test covers the
terminal against a real container.

## Read first

- Touches: `crates/`, `Cargo.toml`
- G-12 of the specification.
- The ADR ARC-crates-with-devcontainer-model, which a new crate supersedes.

## Blocked by

- docs/plan/workspaces-and-agents/03-server-terminal.md
- docs/plan/workspaces-and-agents/05-up-ls-use.md

## Mode

with the human: the UI's technology is an ADR the maintainer decides first.
