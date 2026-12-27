# SEC-lifecycle-and-host-commands: Lifecycle commands run in the Workspace through the Brood Server, the host command only for a local folder or on request

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, every command that starts a Workspace

## Context

A definition names commands for moments of a container's life. `initializeCommand` runs on the
host before the container is created or started. `onCreateCommand` and `postCreateCommand` run
once in a new container, and `postStartCommand` at each start. Each takes three forms: a string
run by a shell, an array run without one, and an object whose entries run in parallel. NUC
projects use them; Brood's own definition makes a folder with `initializeCommand` and sets git
hooks with `postStartCommand`. `brood up` runs them and reports the output of each as it comes
(G-11).

`initializeCommand` is code of a repository that runs on the user's machine, outside every
container. A local folder is trusted as the user's own. Whoever writes there, an agent in its
Workspace included, decides what the next start runs. For a Git URL, `brood up` fetched it a moment
ago from a repository the user may not have read. The specification forbids it: the
`devcontainer.json` of a Git URL runs no command on the host without the user's instruction
(*Threats & Forbidden Actions*).

Brood starts every process in a Workspace through the Brood Server, which runs as the
Workspace's user with its `remoteEnv`
([API-server-relay-and-listen-ports §1](API-server-relay-and-listen-ports.md)). A command that fails
leaves a Workspace without what it should have set up. VS Code shows the failure and keeps the
container.

## Decision

We will run the lifecycle commands through the Brood Server, and the host command only for a
local folder or on request.

1. **Subset.** `initializeCommand`, `onCreateCommand`, `postCreateCommand`, and
   `postStartCommand` are in the subset of
   [API-definition-subset-grown-by-adrs §3](API-definition-subset-grown-by-adrs.md).
   `updateContentCommand`, `postAttachCommand`, and `waitFor` stay refused.
2. **Forms.** A string runs through `/bin/sh -c`, and an array runs as written without a shell.
   An object runs its entries in parallel, each a string or an array. Each command in the
   container runs through the user's login shell, for the environment a login sets. Every
   command runs with its standard input closed. Variables are substituted as in every other
   property.
3. **Container.** `onCreateCommand` and `postCreateCommand` run in this order, as the Workspace's
   user, in its folder, through the Brood Server.
   - Brood records their success in the file `/var/lib/brood/created` of the container, written
     as root. Until that file exists, each `brood up` runs them again.
   - `postStartCommand` runs after them on each start of the container, and after create
     commands that ran in a running container.
4. **Host.** `initializeCommand` runs on the host before Brood creates or starts the container,
   in the source folder.
   - For a Git URL, `brood up` must refuse it by name, unless `--allow-host-command` asks for it.
     The refusal comes before `brood up` runs anything of the definition.
   - With that flag, the command runs in the folder of a clone on the host. For a clone in the
     volume, it runs in the user's home.
   - The API's start takes the same choice as `allowHostCommand`.
   - A clone into a host folder stays there after a refusal, and `brood up` on that folder
     starts it as a local folder. The refusal says so.
5. **Output.** `brood up` reports the output of each command as it comes, after a phase that
   names the command. A command that fails ends `brood up` with an error naming the property,
   the entry of an object, and the exit status. The container stays.
6. **Order.** The host command runs before the container is created or started. The container's
   commands run after the Brood Server is placed and Claude Code installed.

**Out of scope:**

- `updateContentCommand`, `postAttachCommand`, and `waitFor`;
- a timeout for a command;
- running a lifecycle command in a Workspace that runs already and has run its commands.

## Latitude

None.

## Alternatives considered

- **Run the host command for every source** — a repository fetched by URL would run code on the
  user's machine before the user read it.
- **Never run the host command** — a local folder such as Brood's own would start without what
  its host command prepares.
- **Run the container's commands by the engine's exec, not the Brood Server** — no `remoteEnv`,
  and a second way into the container beside the Exec Tunnel.
- **Run the create commands only once per container, whatever their outcome** — a Workspace whose
  `postCreateCommand` failed would stay without it until it was created again.
- **Remove the container when a command fails** — the user loses the container in which to see
  what failed.

## Sources / Prior art

- The Dev Container JSON reference, lifecycle scripts:
  <https://containers.dev/implementors/json_reference/#lifecycle-scripts>.
- The `devcontainer` CLI, which records the create commands as done in the container:
  <https://github.com/devcontainers/cli>.

## Consequences

- Positive: a NUC project's hooks and toolchains are in place as in VS Code.
- Positive: a URL runs nothing on the host unless the user asks.
- Negative / trade-offs: a slow `postCreateCommand` makes `brood up` slow, with no timeout.
- Negative / trade-offs: a definition with `updateContentCommand` or `postAttachCommand` is still
  refused.
- Follow-ups: a timeout, and the commands Brood still refuses.

## Enforcement

Each test below cites this ADR with a `Verifies:` marker.

- The unit tests of `brood-devcontainer` in `crates/brood-devcontainer/tests/lifecycle.rs` read the
  three forms and refuse the commands of clause 1 that stay refused.
- The unit tests of `brood-core` in `crates/brood-core/src/workspace.rs` run the host command for a
  local folder and refuse it for a Git URL without the request. They refuse it too at a start by
  the folder of a Git URL's clone.
- The integration test in `crates/brood-cli/tests/workspaces.rs`, run in CI, runs each kind of
  command, a failing one included, and starts a stopped Workspace again.
- A test of the page in `crates/brood-api/tests/page/` shows the command of a Git URL's start
  refused for it.
