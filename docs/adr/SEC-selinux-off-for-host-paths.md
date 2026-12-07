# SEC-selinux-off-for-host-paths: A container that mounts a host path, by a bind or a volume named by its path, runs without SELinux separation where the engine enforces SELinux

- **Status:** 🟡 proposed
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, every command that creates a Workspace or clones a Git URL into a host folder
- **Supersedes:** [SEC-selinux-off-for-host-binds](SEC-selinux-off-for-host-binds.md)

## Context

On a Linux host with SELinux enforcing, the engine runs a container's processes in the type
`container_t`. That type reads and writes only files of the type `container_file_t`. A folder
under `/home` carries `user_home_t`, and one under `/data` carries `default_t`. The container
reads neither. A Workspace started from a folder under `/data` on Fedora, SELinux enforcing,
rootless Podman, fails in its own folder with `ls: cannot open directory '.': Permission
denied`.

Brood binds host paths into a Workspace's container in several places:

- the workspace folder of a local folder's source (`workspaceMount`);
- each bind of a host path in the Definition's `mounts`;
- the shared logins, such as `~/.claude`
  ([SEC-logins-shared-with-local-sources](SEC-logins-shared-with-local-sources.md));
- the host display's sockets and cookie
  ([SEC-host-display-for-workspace](SEC-host-display-for-workspace.md)).

The helper container that clones a Git URL into a host folder binds that folder, too
([ARC-git-urls-cloned-by-helper](ARC-git-urls-cloned-by-helper.md)). A Feature's bind of a host
path is refused
([API-devcontainer-json-subset-with-features §11](API-devcontainer-json-subset-with-features.md)).
A volume carries the label the engine gives it, which a container reads. A volume whose source is
an absolute path is no such volume: the engine mounts that host path, with its own label, as it
mounts a bind.
[SEC-logins-shared-with-local-sources §4](SEC-logins-shared-with-local-sources.md) already reads
"a mount from the host" as a bind or a volume whose source is an absolute path. The ADR this one
supersedes counted only binds of the Definition's `mounts`. The code has counted a volume named by
an absolute path since the review of that ADR, which this ADR records.

The engine offers two ways out:

- the security option `label=disable`, which runs the container's processes unconfined by
  SELinux, while its other separation stays: namespaces, capabilities, and seccomp;
- a relabel of a bind, `:z` shared or `:Z` private, which rewrites the label of the host path and
  everything below it to `container_file_t`.

VS Code's Dev Containers tooling starts a container under Podman on Linux with `label=disable`.
The maintainer saw `SecurityOpt ['label=disable', 'seccomp=unconfined']` in `podman inspect` of
such a container. Its source adds `label=disable` for every Podman container on Linux, with or
without a host bind and whether or not SELinux is enabled.

Docker and Podman both report an enabled SELinux as the entry `name=selinux` in the
`SecurityOptions` of the engine's `/info`. Docker's daemon turns SELinux off for itself unless it
runs with `selinux-enabled`. It then neither labels its containers nor reports `name=selinux`.

The quality goals weigh in:

- Q-4 asks that the same `brood` work with Docker and Podman on Linux hosts. Fedora and RHEL
  enforce SELinux by default, and Podman is their engine. Without a way out, every Workspace
  from a host folder fails there.
- Q-1 asks that a Workspace never reach the host's daemon. Brood binds no daemon socket, with
  SELinux or without it. SELinux is a second wall around what a process in the container reaches
  of the host. The binds then decide what the container reaches of the host's files.
- The threats name `~/.claude` and the `gh` token as assets. A relabel would give them the label
  every container on the host reads.
- The threats trust a Git URL's `devcontainer.json` with nothing beyond its own Workspace. A
  switch its Definition sets could lower its own separation.

## Decision

We will create each container that binds a host path with `label=disable` where the engine
reports SELinux, and name it in the start.

1. **When.** Brood creates a container with `label=disable` only where both hold:
   - the engine reports `name=selinux` among its security options;
   - at least one mount of the container is a mount of a host path: a bind, or a volume whose
     source is an absolute path.
2. **Which binds.** Brood must count every bind the container is created with:
   - the workspace folder;
   - a bind of a host path in the Definition's `mounts`, and a volume there whose source is an
     absolute path;
   - the shared logins;
   - the host display's sockets and cookie.
3. **Which containers.** The rule holds for the Workspace's container and for the helper container
   that clones a Git URL into a host folder.
   A container without a bind of a host path keeps the engine's SELinux separation:
   - a Git URL's Workspace in a volume without host binds;
   - the helpers that fetch and install Features;
   - the helpers that read a volume.
4. **Report.** Brood must name a new Workspace's container with `label=disable` in the phase
   `selinux-off` of `brood up` and of the API's start. Its detail must say that SELinux does not
   separate that container from the host.
5. **No relabel.** Brood must not relabel a bind with `:z` or `:Z`.
6. **No switch.** Neither the Definition nor a flag of `brood up` turns this off.
7. **Existing containers.** A container keeps what it was created with. A container created
   without `label=disable` keeps its SELinux separation, and its user removes it to get the
   option.

**Out of scope:**

- a switch in `customizations.brood` or on the command line to keep SELinux with host binds;
- AppArmor, which confines by path and not by label;
- the `securityOpt` a Feature asks for, which stays accepted and not applied
  ([API-devcontainer-json-subset-with-features §11](API-devcontainer-json-subset-with-features.md));
- macOS and Windows, whose engines run in a virtual machine of their own.

## Latitude

None.

## Alternatives considered

- **Count binds alone** — the ADR this one supersedes counted the binds of the Definition's
  `mounts`. A volume named by an absolute path mounts the same host folder, which a container
  under SELinux cannot read either, so its Workspace failed as a bind's did before.
- **Relabel each bind with `:z` or `:Z`** — the relabel rewrites the labels of the host's files
  for good, the whole tree below the bind. `~/.claude` is shared with the host and with other
  containers. `:Z` would lock out the host's own tools and every other Workspace. `:z` would give
  the host's logins the label every container reads. A relabel of `/home` or of a large tree takes
  long and can break the host's own policy.
- **`label=disable` on every container, as VS Code does under Podman** — a Git URL's Workspace in
  a volume, without host binds, would lose SELinux for nothing. That Workspace holds code nobody
  on the host has read yet.
- **A switch in `customizations.brood`** — the maintainer chose none. A switch that keeps
  SELinux would leave such a Workspace failing. A switch that a Definition sets would let a Git
  URL's Definition lower its own separation.
- **Do nothing** — every Workspace from a host folder fails on Fedora and RHEL with SELinux
  enforcing, and Q-4 fails there.
- **A policy module of Brood's own for the host** — Brood would install SELinux policy as root on
  each host, which the user may not have.

## Sources / Prior art

- The `devcontainer` CLI adds `--security-opt label=disable` for Podman on Linux, in
  `getPodmanArgs` of `src/spec-node/singleContainer.ts`, at commit
  `38106be70f3ae96eb8632ef2f0568e927b454d19`:
  <https://github.com/devcontainers/cli/blob/38106be70f3ae96eb8632ef2f0568e927b454d19/src/spec-node/singleContainer.ts>.
- Podman's Docker-compatible `/info` adds `name=selinux` where SELinux is enabled, in
  `pkg/api/handlers/compat/info.go` at commit `e8bbd38c0b9d8ad34535ec0664f6808e1ffd4080`:
  <https://github.com/containers/podman/blob/e8bbd38c0b9d8ad34535ec0664f6808e1ffd4080/pkg/api/handlers/compat/info.go>.
- Docker's daemon adds `name=selinux` likewise, in `daemon/info.go` at commit
  `923ba4711318c3acb08e43711860b213e441faff`:
  <https://github.com/moby/moby/blob/923ba4711318c3acb08e43711860b213e441faff/daemon/info.go>.
  It turns SELinux off without `selinux-enabled`, in `daemon/daemon_unix.go` at the same commit.
- The Docker API's `SecurityOptions` of `/info` and `SecurityOpt` of a container's host
  configuration, as the crate `bollard-stubs` 1.53.1-rc.29.3.1 documents them.
- Podman's `--security-opt label=disable` and the relabels `:z` and `:Z`:
  <https://docs.podman.io/en/latest/markdown/podman-run.1.html#security-opt-option>.
- The maintainer's observation on Fedora of 2026-12-07, restated in the Context.

## Consequences

- Positive: a Workspace from a host folder starts and writes into its folder on Fedora and RHEL
  with SELinux enforcing (Q-4).
- Positive: Brood changes no label on the host, and `~/.claude` keeps its own.
- Positive: a Workspace without host binds keeps SELinux.
- Negative / trade-offs: a process in a Workspace with a host bind runs unconfined by SELinux.
  A process that escapes the container's namespaces meets no SELinux wall on the host. Q-1 holds:
  Brood binds no daemon socket either way.
- Negative / trade-offs: a local folder's Workspace has a host bind almost always. On such a host,
  SELinux then guards nearly no Workspace but a Git URL's in a volume.
- Follow-ups: a switch that keeps SELinux and relabels a bind the user names; a CI measure on a
  host with SELinux enforcing, which no runner offers today.

## Enforcement

Tests of `brood-core` on the fake Backend, in `crates/brood-core/src/workspace.rs`, cite this
ADR with a `Verifies:` marker:

- with SELinux and a host bind, the Workspace's container gets `label=disable`, and the start
  names the phase `selinux-off`;
- with SELinux and no host bind, the container gets no security option, and no such phase;
- without SELinux, the container gets no security option;
- with SELinux, the helper that clones into a host folder gets `label=disable`.

A unit test of the Docker Backend in `crates/brood-core/src/docker.rs` finds SELinux in
`name=selinux` among the engine's security options, and not in other entries. It cites this ADR
with a `Verifies:` marker too. The unit test
`a_volume_named_by_an_absolute_path_counts_as_a_host_path_and_a_named_one_does_not` in
`crates/brood-core/src/lib.rs` gives a volume named by an absolute path `label=disable` and keeps
SELinux for a named volume (clause 2).
