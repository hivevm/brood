# Ticket: brood up starts a local folder as a Workspace; brood ls and brood use pick one

## What to build

`brood up <folder>` runs `devcontainer up` on the folder, reads its JSON result, labels the
container as a Workspace with its name and source, and places the Brood Server. `brood ls` lists
the Workspaces with name, source, and state. `brood use <name>` makes one current, and
`brood shell` and `brood ping` without a container act on it.

## Acceptance criteria

- [ ] Given a folder with a `devcontainer.json`, when the user runs `brood up <folder>`, then a
  Workspace named after the folder runs at `/workspaces/<name>` and `brood ping` reaches it.
- [ ] Given two Workspaces, when the user runs `brood ls`, then both appear with name, source, and
  state.
- [ ] Given two Workspaces, when the user runs `brood use <name>` and then `brood ping`, then the
  ping reaches the Workspace chosen.
- [ ] Given a Workspace named `x`, when the user runs `brood up` on another folder named `x`, then
  Brood refuses with a message naming the existing Workspace.
- [ ] Given no `devcontainer` CLI on the `PATH`, when the user runs `brood up`, then Brood fails
  with a message that names the CLI and how to install it.

Tested by: unit tests cover the names and the refusal through a fake Backend. An integration test
starts a Workspace through the CLI on the runner.

## Read first

- Touches: `crates/brood-core/`, `crates/brood-cli/`, `.github/workflows/checks.yml`
- G-3, G-5, G-11 of the specification. Glossary: Workspace.
- The ADRs API-devcontainer-cli-starts-workspaces and ARC-workspace-paths-per-checkout.

## Blocked by

- docs/plan/workspaces-and-agents/01-exec-tunnel-tracer-bullet.md
- docs/plan/workspaces-and-agents/03-server-terminal.md

## Mode

with the human: the version of the `devcontainer` CLI Brood requires and the characters a name
may hold are decisions the ticket takes with the maintainer.
