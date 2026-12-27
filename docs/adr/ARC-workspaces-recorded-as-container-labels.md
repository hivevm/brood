# ARC-workspaces-recorded-as-container-labels: The engine's container labels are the only record of the Workspaces, and one file names the current one

- **Status:** ⚪ superseded by [ARC-record-labels-in-one-module](ARC-record-labels-in-one-module.md)
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, every command that finds or lists a Workspace

## Context

`brood ls` lists the Workspaces with their name, source, and state, and `brood use` makes one
current for the commands that follow (G-8). The UI shows every Workspace (G-36). Brood therefore
needs to know which containers are Workspaces, and which one the user chose.

Brood creates each Workspace's container itself
([API-subset-grown-by-accepted-adrs §1](API-subset-grown-by-accepted-adrs.md)),
so it sets the container's labels. The engine keeps a container's labels as long as the container
exists, and reports its state. Other ADRs put further labels of their own on a Workspace's
container or image. This ADR decides only the labels that make a container a Workspace.

A record of Brood's own beside the engine would drift from it. A user may remove a container with
`docker rm`, or start it from VS Code, without Brood seeing either.

## Decision

We will record each Workspace only as labels on its container, and the current Workspace as its
name in one file per user.

1. **Labels.** `brood up` must create the container with the labels `brood.workspace=<name>` and
   `brood.source=<source>`. `<source>` is the canonical absolute path of the local folder, so
   each folder has one spelling.
2. **Listing.** `brood ls` must list the containers that carry the label `brood.workspace`, with
   the name, the source, and the state the engine reports. It must list them through the
   Backend ([ARC-backends-open-to-new-operations](ARC-backends-open-to-new-operations.md)).
3. **No record of its own.** Brood must not keep a list of Workspaces outside the engine.
4. **Again.** `brood up` on a source whose Workspace exists must not create a second container.
   It must start that container where it is stopped.
5. **Current Workspace.** `brood use <name>` must write the name into
   `$XDG_STATE_HOME/brood/current`, or into `~/.local/state/brood/current` where the variable is
   unset.
6. **Resolution.** A command given no container must act on the current Workspace's container,
   found by its label. Without a current Workspace, or when its container is gone, the command
   must fail with a message that says so and names `brood use`.

**Out of scope:**

- the label `brood.source` of a source from a Git URL, which
  [ARC-git-urls-cloned-by-helper §8](ARC-git-urls-cloned-by-helper.md) decides;
- Workspaces on several hosts.

## Latitude

None.

## Alternatives considered

- **A file of Brood's own listing the Workspaces** — it drifts from the engine whenever a
  container is removed or started without Brood, and needs repairs the labels never need.
- **The container's name as the record, such as `brood-<name>`** — names are unique per engine,
  but a name holds no source, and a user renames a container more easily than a label changes.
- **The current Workspace as an environment variable** — it holds only in one shell, and
  `brood use` cannot set it in the shell that called it.
- **The current Workspace as a label on its container** — changing it would touch two
  containers, and the engine cannot change a container's labels once it is created.

## Sources / Prior art

- Docker Engine API, labels of a container and the `label` filter of the container list:
  <https://docs.docker.com/reference/api/engine/>.
- The XDG Base Directory Specification, `XDG_STATE_HOME`:
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- `docker context use`, which records the current context in a file of the user's.

## Consequences

- Positive: removing a container removes its Workspace from `brood ls` at once, with nothing to
  repair.
- Negative / trade-offs: VS Code's *Reopen in Container* finds containers by its own labels, not
  by Brood's, and starts a container of its own for the same folder.
- Negative / trade-offs: a container that someone labels `brood.workspace` by hand appears as a
  Workspace.
- Negative / trade-offs: nothing locks between the check of a name and the start. Two
  `brood up` at once on two folders of one name can both start a Workspace, and `brood use` then
  picks one of them.

## Enforcement

Each of these tests cites this ADR with a `Verifies:` marker:

- The unit tests of `brood-core` in `crates/brood-core/src/workspace.rs` run through a fake
  Backend. They label a new container, list Workspaces, start one again without a second
  container, and resolve the current one.
- The engine test in `crates/brood-cli/tests/workspaces.rs` lists two Workspaces and resolves the
  current one through a real engine.
