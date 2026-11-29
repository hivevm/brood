# Spec: Many Workspaces, each with its agents, driven from one CLI and UI

## Problem

A team member who works several tickets at once with coding agents opens one VS Code window per
Dev Container, clones by hand, and attaches to each container to start a terminal, Claude Code, or
the `nuc` checks. Nothing starts, lists, switches between, and drives these containers from one
place, and a dispatching agent cannot drive them at all.

## Solution

The user runs `brood up` on a local folder or a Git URL and gets a Workspace. `brood ls` lists the
Workspaces, and `brood use` picks one. `brood shell` opens a terminal in it. Brood starts Claude
Code in a Workspace, interactively or headless, and runs the `nuc` checks there. For a ticket of a
NUC project it starts a Ticket Workspace of its own. A UI shows every Workspace and drives each as
the CLI does. Underneath, every Workspace carries a Brood Server that `brood` reaches through an
Exec Tunnel.

## Existing behaviour

Greenfield, nothing exists yet. The first ticket lays the Cargo workspace, the golden path, and
its test pattern.

## Goals served

- G-1 to G-12.
- Q-1 to Q-5.

## User stories

1. As a developer, I want `brood ping <container>` to show the server version and user of a
   running Dev Container, so that I know Brood can drive it.
2. As a developer, I want a clear error when client and server speak different protocol versions,
   so that I know to update instead of debugging a broken call.
3. As a developer, I want the Exec Tunnel to survive many calls and long idle periods, so that a
   terminal or an agent session does not drop.
4. As a developer, I want `brood shell` to open an interactive terminal in a Workspace, so that I
   work there without VS Code.
5. As an agent, I want to read, write, and list files and to start, watch, and stop processes in a
   Workspace, so that I can work there headless.
6. As a developer, I want `brood up <folder>` to start the folder's Dev Container as a Workspace,
   so that I start it without VS Code and without Node.js on the host.
7. As a developer, I want `brood ls` and `brood use` to list Workspaces and pick one, so that
   later commands know where to act.
8. As a developer, I want `brood up <git-url>` to clone the repository into the volume
   `dc-projects` and start it, so that I need no local checkout.
9. As a developer, I want to start Claude Code in a Workspace, interactively or headless with a
   prompt, so that one agent works each ticket.
10. As a developer, I want every Workspace to share my logins of Claude Code and `gh`, so that I
    log in once on the host.
11. As a dispatching session, I want to start a Ticket Workspace for a ticket of a NUC project and
    run its `nuc` checks, so that each ticket runs in a container of its own.
12. As a developer, I want a UI that shows every Workspace and lets me switch between them, so that
    I see all the work at a glance.
13. As a developer, I want Brood to refuse a `devcontainer.json` with a property it does not
    interpret, naming the property, so that no Workspace silently differs from its definition.

## Implementation decisions

- Six crates with a fixed dependency graph: the protocol, the Brood Server, the definition model,
  the core with the Backends, the client, and the CLI.
- The Brood Server speaks gRPC on its standard streams. The core uploads it into the container
  under a path of its version and starts it by an exec, whose streams are the Exec Tunnel.
- The first call on every tunnel is the Handshake. A protocol version mismatch ends the session
  before any other call.
- The Docker API, through one Backend, serves Docker, Podman, and Kiri alike.
- Brood reads `devcontainer.json` in its own crate, a subset of properties that grows, and refuses
  every other property by name. The core starts the container from the model through the
  Backend.
- Where the state of the Workspaces and the current Workspace of `brood use` live is a decision of
  the ticket of `brood up`, recorded as a proposed ADR before its work.
- Every UI drives Brood through a local HTTP and WebSocket API that `brood serve` offers, so that
  its technology can change at any time. The first UI is a web UI of plain HTML and JavaScript,
  embedded in `brood` (API-ui-through-local-http-api).

## Testing decisions

- The golden path's test pattern: a gRPC client and the Brood Server's service in one process,
  joined by an in-memory duplex stream. It covers the Handshake and each service without an
  engine.
- The core is tested through a fake Backend; the definition model by plain unit tests, without an
  engine.
- Each ticket adds an integration test marked `#[ignore]`, run by the job `integration` against
  the runner's Docker, for what crosses a real engine.
- The structural test of the crate graph runs with the unit tests.

## Out of scope

- An editor of Brood's own.
- Kubernetes.
- Stopping, removing, and rebuilding Workspaces beyond what the tickets name.
- Release archives and installers.

## ADR impact

Binding: every ADR in the index of `docs/adr/`, and the `NUC-` base, above all
NUC-container-hides-host-daemon, NUC-decisions-cite-tests, and NUC-large-work-is-planned. The UI
follows API-ui-through-local-http-api; its first ticket decides the serving crate by an ADR that
supersedes ARC-crates-with-devcontainer-model. The agents' ticket shares the logins with every
Workspace, as SEC-claude-config-shared-by-default decides.
