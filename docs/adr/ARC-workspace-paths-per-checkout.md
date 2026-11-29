# ARC-workspace-paths-per-checkout: Each Workspace lies at /workspaces/<name>, a second checkout of a repository at <repo>--<ticket>

- **Status:** ⚪ superseded by [ARC-workspace-paths-and-clone-targets](ARC-workspace-paths-and-clone-targets.md)
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, every command that creates a Workspace
- **Extends:** NUC-container-hides-host-daemon §5

## Context

A NUC project mounts its repository at `/workspaces/` and its directory name
([NUC-container-hides-host-daemon §5](NUC-container-hides-host-daemon.md)). An agent keys its
memory by that path. Brood starts many Workspaces at once (G-5), several of them checkouts of one
repository for different tickets (G-9). If two Workspaces share a path, their agents share memory
and their names collide in `brood ls`.

Sources from a Git URL are cloned into the volume `dc-projects`, one subfolder per Workspace (G-4).
The subfolder's name is the name of the Workspace.

## Decision

We will give each Workspace the path `/workspaces/<name>`, where the name is unique on the host
and a second checkout of a repository is named `<repo>--<ticket>`.

1. **Path.** The Workspace must mount its source at `/workspaces/<name>`. A definition that sets a
   `workspaceFolder` of its own keeps it, and Brood must not change it.
2. **Name.** The name of a Workspace from a local folder is the folder's name. The name of a
   Workspace from a Git URL is the repository's name.
3. **Ticket checkouts.** A Ticket Workspace must be named `<repo>--<ticket>`. `<ticket>` is the
   file name of the ticket without its extension.
4. **Uniqueness.** `brood-core` must refuse to create a Workspace whose name another Workspace on
   the same host already has. A Workspace started again from its own source is the same one.
5. **Volume.** A source from a Git URL must be cloned into the subfolder `<name>` of the volume
   `dc-projects`.

6. **Characters.** A name must start with a letter or a digit, hold only letters, digits, `.`,
   `_`, and `-`, and be at most 63 characters long. Brood must refuse a source whose name breaks
   this rule, and never rewrite the name.

**Out of scope:** names across hosts.

## Latitude

None.

## Alternatives considered

- **A random or numbered suffix** — unique, but a reader cannot tell which ticket a Workspace holds.
- **One path for every Workspace, `/workspace`** — agents would share memory across Workspaces,
  which [NUC-container-hides-host-daemon §5](NUC-container-hides-host-daemon.md) exists to prevent.
- **Nested paths, `/workspaces/<repo>/<ticket>`** — a NUC project mounts at one level, so its
  tools would see a path they do not expect.
- **Names rewritten to fit, such as spaces turned into `-`** — the name would differ from the
  folder a Definition mounts at `/workspaces/<folder>` by default, and a reader could not tell
  which folder a Workspace holds.

## Sources / Prior art

- [NUC-container-hides-host-daemon §5](NUC-container-hides-host-daemon.md), and the
  `workspaceFolder` default of the Dev Container specification —
  <https://containers.dev/implementors/json_reference/>.

## Consequences

- Positive: agent memory stays per Workspace, and `brood ls` shows the ticket in the name.
- Negative / trade-offs: a repository name with `--` in it reads ambiguously.

## Enforcement

A unit test of `brood-core` derives the names of clauses 2 and 3 and refuses a duplicate. It cites
this ADR with a `Verifies:` marker.
