# API-devcontainer-cli-starts-workspaces: The official devcontainer CLI starts every Workspace

- **Status:** 🟡 proposed
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, every command that creates or starts a Workspace

## Context

`brood up` starts a Dev Container from a local folder or a Git URL (G-3, G-4). The Dev Container
specification covers images, Dockerfiles, Compose, Features, lifecycle commands, and their
merging. Its reference implementation is the `devcontainer` CLI of the Dev Containers project, the
one VS Code uses. The specification lists an implementation of its own as a non-goal.

The CLI's `up` command prints a JSON result on its last line of standard output. The result names
the container, the remote user, and the remote workspace folder. Brood needs exactly these three to
place a Brood Server and to address the Workspace.

## Decision

We will start every Workspace through the `devcontainer up` command of the official CLI and read
its JSON result.

1. **Start.** `brood-core` must start a Workspace by running `devcontainer up --workspace-folder
   <folder>` with the arguments the Workspace needs.
2. **Result.** `brood-core` must read the container, the remote user, and the remote workspace
   folder from the JSON result of `up`. It must not guess them from labels when `up` ran.
3. **Found containers.** A command that works on a running container Brood did not start may read
   the `devcontainer.metadata` label for the remote user.
4. **No own implementation.** Brood must not build images, apply Features, or run lifecycle
   commands of a Dev Container itself.
5. **Missing CLI.** When the `devcontainer` CLI is not on the `PATH`, `brood up` must fail with a
   message that names the CLI and how to install it.

**Out of scope:**

- stopping and removing a Workspace, which the Backend does through the engine's API;
- the version of the CLI Brood requires, which the ticket of `brood up` settles.

## Latitude

None.

## Alternatives considered

- **An implementation of the specification in Rust** — a non-goal of the specification, and a
  moving target of Features and Compose merging.
- **Driving VS Code's server** — ties Brood to one editor, which the vision does not.
- **A third-party implementation, such as DevPod** — brings its own provider model and agent, a
  second Brood Server in each container.

## Sources / Prior art

- Dev Containers CLI — <https://github.com/devcontainers/cli>, the reference implementation.
- Dev Container specification — <https://containers.dev/implementors/spec/>.
- Dev Container metadata label — <https://containers.dev/implementors/reference/#labels>.

## Consequences

- Positive: Features, Compose, and lifecycle commands work as they do in VS Code, without Brood
  code for them.
- Negative / trade-offs: the host needs Node.js and the CLI, and Brood depends on the shape of
  the JSON result.
- Follow-ups: how Brood pins or checks the CLI's version.

## Enforcement

The integration test of `brood up` starts a Workspace through the CLI in the job `integration` and
cites this ADR with a `Verifies:` marker. Until that ticket lands, this ADR stays proposed.
