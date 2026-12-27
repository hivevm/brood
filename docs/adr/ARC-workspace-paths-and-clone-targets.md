# ARC-workspace-paths-and-clone-targets: Each Workspace lies at /workspaces/<name>, a second checkout at <repo>--<ticket>, a clone in dc-projects or a host folder the user names

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, every command that creates a Workspace
- **Extends:** NUC-container-hides-host-daemon §5

## Context

A NUC project mounts its repository at `/workspaces/` and its directory name
([NUC-container-hides-host-daemon §5](NUC-container-hides-host-daemon.md)). An agent keys its
memory by that path. Brood starts many Workspaces at once (G-8). Several of them can be Ticket
Workspaces of one repository, one per ticket that agents work in parallel
([OPS-agents-work-tickets-in-parallel](OPS-agents-work-tickets-in-parallel.md)). If two
Workspaces share a path, their agents share memory and their names collide in `brood ls`.

A source from a Git URL is cloned into the volume `dc-projects`, one subfolder per Workspace
(G-6), by a helper container
([ARC-git-urls-cloned-by-helper](ARC-git-urls-cloned-by-helper.md)). The user may name a host
folder instead, with `--into`, in the web UI's start, or by the setting `start.cloneInto`
([API-settings-file-with-program-keys](API-settings-file-with-program-keys.md)), to open the
checkout on the host too. Removing a Workspace keeps its clone (G-16).

## Decision

We will give each Workspace the path `/workspaces/<name>`, where the name is unique on the host
and a second checkout of a repository is named `<repo>--<ticket>`.

1. **Path.** The Workspace must mount its source at `/workspaces/<name>`. A Definition that sets
   a `workspaceFolder` of its own keeps it, and Brood must not change it.
2. **Name.** The name of a Workspace from a local folder is the folder's name. The name of a
   Workspace from a Git URL is the repository's name.
3. **Ticket checkouts.** A Ticket Workspace must be named `<repo>--<ticket>`. `<ticket>` is the
   file name of the ticket without its extension.
4. **Uniqueness.** `brood-core` must refuse to create a Workspace whose name another Workspace on
   the same host already has. A Workspace started again from its own source is the same one.
5. **Clone target.** Brood must clone a source from a Git URL into the subfolder `<name>` of the
   volume `dc-projects`. Where the user names a host folder, Brood must clone it into the
   subfolder `<name>` of that folder instead. That clone starts as a local folder.
6. **Characters.** A name must start with a letter or a digit, hold only letters, digits, `.`,
   `_`, and `-`, and be at most 63 characters long. Brood must refuse a source whose name breaks
   this rule, and must never rewrite the name.

**Out of scope:** names across hosts.

## Latitude

None.

## Alternatives considered

- **A random or numbered suffix** — unique, but a reader cannot tell which ticket a Workspace
  holds.
- **One path for every Workspace, `/workspace`** — agents would share memory across Workspaces,
  which [NUC-container-hides-host-daemon §5](NUC-container-hides-host-daemon.md) exists to
  prevent.
- **Nested paths, `/workspaces/<repo>/<ticket>`** — a NUC project mounts at one level, so its
  tools would see a path they do not expect.
- **Clones only in the volume** — an earlier decision took the same paths and names, and cloned a
  Git URL into `dc-projects` alone. It did not stand: a user who wants the checkout on the host,
  to open it there too, had to clone it by hand.
- **Names rewritten to fit, such as spaces turned into `-`** — the name would differ from the
  folder a Definition mounts at `/workspaces/<folder>` by default, and a reader could not tell
  which folder a Workspace holds.

## Sources / Prior art

- [NUC-container-hides-host-daemon §5](NUC-container-hides-host-daemon.md), and the
  `workspaceFolder` default of the Dev Container specification:
  <https://containers.dev/implementors/json_reference/>.

## Consequences

- Positive: agent memory stays per Workspace, and `brood ls` shows the ticket in the name.
- Positive: a clone in a host folder is a local folder from then on, which the host's editor
  opens too.
- Negative / trade-offs: a repository name with `--` in it reads ambiguously.

## Enforcement

Each of these tests cites this ADR with a `Verifies:` marker:

- The unit tests of `brood-core` in `crates/brood-core/src/workspace.rs` derive the names of
  clauses 2 and 3, check the characters of clause 6, and refuse a duplicate.
  `the_folder_and_the_name_a_start_records_are_those_named_gives_per_source` there checks the
  folder and the name a start records for each kind of source.
- Unit tests in `crates/brood-core/src/git.rs` check where a clone into a host folder lies when
  the folder is named through a link.
- The tests of the start's preview in `crates/brood-api/tests/api.rs` and
  `crates/brood-api/tests/page/mod.rs` check that the API and the web UI name the folder and the
  clone target of clause 5 as a start records them.
- The engine tests in `crates/brood-cli/tests/workspaces.rs` start Workspaces from local folders
  at their paths.
- The engine tests in `crates/brood-cli/tests/git_sources.rs` clone a Git URL into the volume and
  into a host folder.
