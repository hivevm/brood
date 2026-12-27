# ARC-git-urls-cloned-by-helper: A short-lived container with git clones a Git URL, and a volume clone mounts only its subfolder

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-cli/`, every command that starts a Workspace from a Git URL

## Context

`brood up <git-url>` clones a repository and starts it as a Workspace (G-6), into the volume
`dc-projects` or into a host folder the user names
([ARC-workspace-paths-and-clone-targets §5](ARC-workspace-paths-and-clone-targets.md)). The
engine's API writes no file into a volume by itself. A process in a container must do it. Brood
reads the Definition itself
([API-definition-subset-grown-by-adrs](API-definition-subset-grown-by-adrs.md)).
It needs the clone's `devcontainer.json` before it creates the Workspace's container, since the
image and mounts come from there.

The host may have no git. The image a Workspace runs is unknown until its Definition is read, and
it may have no git either.

A clone is a repository someone else wrote. Each read of it on the host's side stays within the
clone and follows no symbolic link
([SEC-url-sources-read-within-clone §2](SEC-url-sources-read-within-clone.md),
[SEC-url-sources-read-within-clone §3](SEC-url-sources-read-within-clone.md)). The helper that
clones into a host folder binds that folder, so where the engine enforces SELinux it is created
with `label=disable`
([SEC-selinux-off-and-no-relabel §3](SEC-selinux-off-and-no-relabel.md)).

## Decision

We will clone a Git URL with a short-lived helper container that runs git, and mount only its
subfolder of the volume into the Workspace.

1. **Helper.** `brood-core` must clone with a container of one git image, named with its digest
   in `brood-core`. A change of the digest is a reviewed change. The helper mounts the volume
   `dc-projects` or the host folder, runs `git clone <url> <name>` there, and is removed once it
   ended. It runs as root for the volume, and as the host's user for a host folder. Under a
   rootless engine the host's user is the container's root. The host needs no git.
2. **Name.** The name is the last segment of the URL's path without a trailing `.git`, checked by
   [ARC-workspace-paths-and-clone-targets §6](ARC-workspace-paths-and-clone-targets.md).
3. **Again.** Where the subfolder holds a clone, Brood must reuse it without fetching or cloning
   again. A clone whose `origin` is another repository must be refused, naming both.
4. **Failure.** A clone that fails must end `brood up` with git's own message, and leave no
   subfolder behind.
5. **Definition.** For a volume clone, Brood must read the Definition from the subfolder through
   the engine's archive API, by a container that mounts the volume. A Definition of a volume
   clone that uses `${localWorkspaceFolder}` must be refused by name, since no host folder holds
   it. `${localWorkspaceFolderBasename}` is the name.
6. **Mount.** A volume clone without a `workspaceMount` of its own must be mounted as a volume
   mount of `dc-projects` with the subpath `<name>`, at `/workspaces/<name>`. No Workspace sees
   another one's clone.
7. **Owner.** Each new container of a volume clone with the mount of clause 6 gets the clone for
   its remote user: after the start, Brood runs `chown -R -h` as root. The remote user is the
   Definition's, otherwise the image's.
8. **Record.** The label `brood.source` of a Workspace from a volume clone holds the URL. A clone on
   the host is a local folder, and its label holds the folder
   ([ARC-record-labels-in-one-module §1](ARC-record-labels-in-one-module.md)).

**Out of scope:**

- private repositories, which need credentials in the helper;
- a branch, tag, or commit to clone, and fetching into an existing clone;
- removing a clone from the volume.

## Latitude

None.

## Alternatives considered

- **git built into `brood`, through a library** — a large dependency, and the tree must still
  reach the volume through a container.
- **The host's git** — git becomes a requirement of the host, and a volume clone still needs a
  container to land.
- **The Workspace's own image** — unknown before the Definition is read, which lies in the clone,
  and it may hold no git.
- **The whole volume at `/workspaces`**, as VS Code clones into a volume — runs on every engine,
  but every Workspace sees every other clone.
- **The helper runs as the remote user** — the user's id is known only inside the Workspace's
  image, and a new subfolder of the volume's root needs root.

## Sources / Prior art

- VS Code, *Clone Repository in Container Volume* —
  <https://code.visualstudio.com/docs/devcontainers/containers#_quick-start-open-a-git-repository-or-github-pr-in-an-isolated-container-volume>.
- Docker Engine API 1.45, `VolumeOptions.Subpath` of a mount —
  <https://docs.docker.com/reference/api/engine/version/v1.45/#tag/Container/operation/ContainerCreate>.
- Docker Engine API, `GET /containers/{id}/archive` —
  <https://docs.docker.com/reference/api/engine/version/v1.45/#tag/Container/operation/ContainerArchive>.

## Consequences

- Positive: a Git URL starts without git on the host, and a clone is shared by no other
  Workspace.
- Negative / trade-offs: the subpath mount needs Docker 26 or later, and a Podman or Kiri whose
  compatible API knows `Subpath`.
- Negative / trade-offs: the git image is one more image in the supply chain, pulled from its
  registry on the first clone.
- Follow-ups: private repositories through the host's shared `gh` login.
- Follow-ups: a branch or commit to clone.

## Enforcement

Each of these tests cites this ADR with a `Verifies:` marker:

- The engine tests in `crates/brood-cli/tests/git_sources.rs` clone a small public repository,
  served from a local container, into the volume and into a host folder, and start both. They
  start the volume clone again without a second clone, and fail on a URL that does not clone.
- The unit tests of `brood-core` in `crates/brood-core/src/git.rs` and
  `crates/brood-core/src/workspace.rs`, and those of `brood-devcontainer` in
  `crates/brood-devcontainer/tests/volume.rs`, check the name, the mount, and the refused
  variable.
