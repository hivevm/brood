# Ticket: brood up starts a local folder as a Workspace; brood ls and brood use pick one

## What to build

`brood up <folder>` reads the folder's definition through `brood-devcontainer`, pulls its image, and
creates and starts the container through the Backend, with its mounts, user, and environment. It
labels the container as a Workspace with its name and source, and places the Brood Server. `brood
ls` lists the Workspaces with name, source, and state. `brood use <name>` makes one current, and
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
- [ ] Given a definition with `features`, when the user runs `brood up` on its folder, then Brood
  refuses with a message that names `features`, and creates no container.
- [ ] Given a Workspace that runs, when the user runs `brood up` on its folder again, then Brood
  reports the same Workspace and creates no second container.

Tested by: unit tests cover the names, the container's settings, and the refusals through a fake
Backend. An integration test starts two Workspaces through `brood up` against the runner's
Docker.

## Read first

- Touches: `crates/brood-core/`, `crates/brood-cli/`
- G-3, G-5, G-11, G-13 of the specification. Glossary: Definition, Workspace.
- The ADRs API-brood-interprets-devcontainer-json and ARC-workspace-paths-per-checkout.

## Blocked by

- docs/plan/workspaces-and-agents/01-exec-tunnel-tracer-bullet.md
- docs/plan/workspaces-and-agents/03-server-terminal.md
- docs/plan/workspaces-and-agents/10-devcontainer-model.md

## Mode

with the human: the characters a name may hold, and where the Workspaces and the current one are
recorded, are decisions the ticket takes with the maintainer.
