# SEC-url-sources-read-within-clone: Brood reads a source from a Git URL only within its clone, and follows no symbolic link there

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, every command that starts a Workspace from a Git URL

## Context

`brood up <git-url>` clones a repository that someone else wrote
([ARC-git-urls-cloned-by-helper](ARC-git-urls-cloned-by-helper.md)). The clone lies in the volume
`dc-projects`, beside the clones of other repositories, or in a host folder given by `--into`.
Brood reads files of it on the host's side: the Definition, its lockfile, and, for a build, the
context, the Dockerfile, and the `.dockerignore`
([ARC-images-built-from-dockerfile](ARC-images-built-from-dockerfile.md)).

A repository can hold paths that leave it: a `context` of `../other`, or a symbolic link such as
`.devcontainer -> ../other/.devcontainer`. The engine's archive API follows a link in the path it
is asked for. A host read follows one too. So a repository can make Brood read another clone, or
a file of the host. It reads it into a Definition, or into a build its own Dockerfile controls.
The *Threats & Forbidden Actions* of the specification name each Workspace's source as an asset.
So are the credentials of the agents and of git. Each Workspace sees its own clone alone
([ARC-git-urls-cloned-by-helper](ARC-git-urls-cloned-by-helper.md)).

The specification trusts a repository cloned from a Git URL, with its `devcontainer.json`, with
nothing beyond its own Workspace. A check at one read and not at another leaves a way out, so
every read of a clone on the host's side meets the same bounds. On 2026-12-07 the maintainer
chose to refuse every link on the way. A clone in a host folder is bounded as one in the volume.

## Decision

We will read a Git URL's source only within its clone, and refuse each symbolic link on the way.

1. **Sources.** These bounds hold for a source from a Git URL, cloned into the volume or into a
   host folder. A local folder is the user's own, and Brood reads it as it lies.
2. **Bounds.** Each file Brood reads of such a source must lie in its clone, its path made normal
   first. Such files are the Definition, its lockfile, and a build's context, Dockerfile, and
   `.dockerignore`. One outside must be refused by name before it is read.
3. **Links.** A symbolic link on the path of such a read must be refused by name, wherever it
   points. The path runs from the clone's root down to the file or folder read. In the volume,
   the engine's stat of each part of the path decides. A part is a link by the bit of a link in
   its mode. It is one by a target that is not its own path too, as Podman names one for every
   path. In a host folder, the file system's `lstat` decides.
4. **Inside a context.** A link inside a build's context goes to the engine as a link. Brood does
   not follow it. A Dockerfile or `.dockerignore` that is a link is refused, since an engine may
   follow it.
5. **One place.** Each read of a clone in the volume goes through one function of `brood-core`,
   which makes the check of clause 3. Each read of a clone in a host folder goes through another.

**Out of scope:**

- what a Workspace's own processes read, which its mounts bound;
- links that resolve within the clone, which a later decision may allow;
- the Git helper's own reads during the clone.

## Latitude

None.

## Alternatives considered

- **Follow a link whose target stays in the clone** — kinder to a monorepo that links
  `.devcontainer`, but the target must be resolved in a helper container, by a tool the helper
  image may not hold, and each resolution is one more race with the engine.
- **Bound the volume only** — a clone into a host folder would read `~/.ssh` into a build by a
  `context` of `../..`, from a repository nobody on the host wrote.
- **Read through a helper that runs in the clone** — the helper's view would bound it, but the
  helper image would need a shell and tools, and each read a container.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- The engine's archive API and its stat of a path, which follows links on the way and names a
  link's target: <https://docs.docker.com/reference/api/engine/>.
- Podman's stat of a container path, which names a target for every path:
  <https://github.com/containers/podman/blob/main/libpod/container_stat_common.go>.
- `lstat(2)`: <https://man7.org/linux/man-pages/man2/lstat.2.html>.

## Consequences

- Positive: no repository a user starts by URL reads another clone or a host file through Brood.
- Positive: one function per place holds the check, so a new read cannot miss it.
- Negative: a repository that links its `.devcontainer` or its Dockerfile within itself is
  refused. VS Code would start it.
- Negative: each read in the volume costs one stat per part of its path.
- Follow-ups: allowing links that stay in the clone, where a project needs them.

## Enforcement

The unit tests of `brood-core` in `crates/brood-core/src/build.rs`,
`crates/brood-core/src/git.rs`, and `crates/brood-core/src/workspace.rs` run with the fake
Backend:

- In the volume, they refuse a link on the way to the Definition, to the lockfile, and to a
  build's context.
- They refuse a link to the Definition of a clone in a host folder, and a context outside it.
- They tell a link from Docker's and Podman's stat.

They cite this ADR with a `Verifies:` marker.
