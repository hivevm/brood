# SEC-selinux-off-and-no-relabel: A container that mounts a host path runs without SELinux separation where the engine enforces SELinux, and Brood relabels nothing

- **Status:** 🟢 accepted
- **Date:** 2026-12-16
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-api/`, every command that creates or starts a Workspace or clones a Git URL into a host folder

## Context

On a Linux host with SELinux enforcing, the engine runs a container's processes in the type
`container_t`. That type reads and writes only files of the type `container_file_t`. A folder under
`/home` carries `user_home_t`, and one under `/data` carries `default_t`. The container reads
neither. A Workspace started from a folder under `/data` on Fedora, SELinux enforcing, rootless
Podman, fails in its own folder with `ls: cannot open directory '.': Permission denied`.

Brood binds host paths into a Workspace's container in several places:

- the workspace folder of a local folder's source (`workspaceMount`);
- each bind of a host path in the Definition's `mounts`;
- the shared logins, such as `~/.claude`
  ([SEC-logins-host-or-none-chosen](SEC-logins-host-or-none-chosen.md));
- the host display's sockets and cookie
  ([SEC-host-display-only-where-asked](SEC-host-display-only-where-asked.md)).

The helper container that clones a Git URL into a host folder binds that folder, too
([ARC-git-urls-cloned-by-helper](ARC-git-urls-cloned-by-helper.md)). A Feature's mount of a host
path is refused ([API-definition-subset-grown-by-adrs §11](API-definition-subset-grown-by-adrs.md)).
A volume carries the label the engine gives it, which a container reads. A volume whose source is an
absolute path is no such volume: the engine mounts that host path, with its own label, as it mounts
a bind. [SEC-home-via-workspace-and-logins §1](SEC-home-via-workspace-and-logins.md) reads "a mount
from the host" in the same way.

The engine offers two ways out:

- the security option `label=disable`, which runs the container's processes unconfined by SELinux,
  while its other separation stays: namespaces, capabilities, and seccomp;
- a relabel of a bind, `:z` shared or `:Z` private, which rewrites the label of the host path and
  everything below it to `container_file_t`.

VS Code's Dev Containers tooling starts a container under Podman on Linux with `label=disable`. The
maintainer saw `SecurityOpt ['label=disable', 'seccomp=unconfined']` in `podman inspect` of such a
container. Its source adds `label=disable` for every Podman container on Linux, with or without a
host bind and whether or not SELinux is enabled.

Docker and Podman both report an enabled SELinux as the entry `name=selinux` in the
`SecurityOptions` of the engine's `/info`. Docker's daemon turns SELinux off for itself unless it
runs with `selinux-enabled`. It then neither labels its containers nor reports `name=selinux`.

A Definition can ask for the second way itself. On 2026-12-16 `brood up` refused a project on a host
with Podman for this mount:

```text
source=/home/<user>/.claude,target=/home/vscode/.claude,type=bind,z
```

Podman's `--mount` takes `z` and `Z` as short forms of `relabel=shared` and `relabel=private`.
Docker's `--mount` takes none of the four. Brood refuses a mount option it does not read (G-9).

Forces:

- Q-4 asks that the same `brood` work with Docker and Podman on Linux hosts. Fedora and RHEL enforce
  SELinux by default, and Podman is their engine. Without a way out, every Workspace from a host
  folder fails there.
- Q-1 asks that Brood give no Workspace a way to the host's daemon. Brood binds no daemon socket,
  with SELinux or without it. SELinux is a second wall around what a process in the container
  reaches of the host. The binds then decide what the container reaches of the host's files.
- The threats name `~/.claude` and the `gh` token as assets. A relabel would give them the label
  every container on the host reads.
- The threats trust a Git URL's `devcontainer.json` with nothing beyond its own Workspace. A switch
  its Definition sets could lower its own separation.
- A refusal of the relabel options helps nobody. The user removes the option from a file that other
  tools read too, and the Workspace then starts as it would have with it. With `label=disable` the
  container reads the folder, and without SELinux the option has no effect.
- The subset grows by an accepted ADR that says how Brood acts on the addition
  ([API-definition-subset-grown-by-adrs §6](API-definition-subset-grown-by-adrs.md)).

## Decision

Where the engine reports SELinux, we will create each container that mounts a host path with
`label=disable`. We will leave the labels of the host as they are. The start names both.

1. **When.** Brood creates a container with `label=disable` only where both hold:
   - the engine reports `name=selinux` among its security options;
   - at least one mount of the container is a mount of a host path: a bind, or a volume whose source
     is an absolute path.
2. **Which binds.** Brood must count every bind the container is created with:
   - the workspace folder;
   - a bind of a host path in the Definition's `mounts`, and a volume there whose source is an
     absolute path;
   - the shared logins;
   - the host display's sockets and cookie.
3. **Which containers.** The rule holds for the Workspace's container and for the helper container
   that clones a Git URL into a host folder. A container without a bind of a host path keeps the
   engine's SELinux separation:
   - a Git URL's Workspace in a volume without host binds;
   - the helpers that fetch and install Features;
   - the helpers that read a volume.
4. **Report.** Brood must name a new Workspace's container with `label=disable` in the phase
   `selinux-off` of `brood up` and of the API's start. Its detail must say that SELinux does not
   separate that container from the host.
5. **No relabel.** Brood must not relabel a bind with `:z` or `:Z`.
6. **No switch.** Neither the Definition nor a flag of `brood up` turns this off.
7. **Existing containers.** A container keeps what it was created with. A container created without
   `label=disable` keeps its SELinux separation, and its user removes it to get the option.
8. **Options.** A mount in the string form may carry `z`, `Z`, `relabel=shared`, or
   `relabel=private`. These options join the subset of
   [API-definition-subset-grown-by-adrs §3](API-definition-subset-grown-by-adrs.md). This holds for
   `mounts`, for `workspaceMount`, and for the `mounts` of a Feature.
9. **Relabel not applied.** Brood must not pass the option to the engine, for a bind and for a
   volume alike. Clauses 1 to 7 alone decide how a container reaches a host path under SELinux.
10. **Relabel reported.** `brood up` and the API's start must name each mount of the Definition with
    such an option in the phase `not-applied`, by its target and the option. A start must do so
    whether or not the engine reports SELinux.
11. **Relabel refused.** Brood must refuse by name, before any call to the engine:
    - any other value of `relabel`;
    - one of the options of clause 8 on a mount of type `tmpfs`;
    - more than one of them on the same mount.

    Brood reads two kinds of mount only through the engine, and must refuse them later:
    - a mount in the Definition of a Git URL, which Brood clones through the engine: before the
      image is pulled or built;
    - a Feature's mount: before the Workspace's container is created
      ([API-definition-subset-grown-by-adrs §11](API-definition-subset-grown-by-adrs.md)).

**Out of scope:**

- a switch in `customizations.brood` or on the command line to keep SELinux with host binds;
- AppArmor, which confines by path and not by label;
- the `securityOpt` a Feature asks for, which stays accepted and not applied
  ([API-definition-subset-grown-by-adrs §11](API-definition-subset-grown-by-adrs.md));
- macOS and Windows, whose engines run in a virtual machine of their own;
- a relabel of any host path;
- the object form of a mount, whose schema has no key for a relabel;
- Podman's other options, such as `U`, and the propagation of a bind;
- `--volume` and `--mount` in `runArgs`, which stay refused.

## Latitude

None.

## Alternatives considered

- **Count binds alone** — an earlier decision counted the binds of the Definition's `mounts`; the
  code counted a volume named by an absolute path since its review. A volume named by an absolute
  path mounts the same host folder, which a container under SELinux cannot read either, so its
  Workspace failed as a bind's did before.
- **Relabel each bind with `:z` or `:Z`** — the relabel rewrites the labels of the host's files for
  good, the whole tree below the bind. `~/.claude` is shared with the host and with other
  containers. `:Z` would lock out the host's own tools and every other Workspace. `:z` would give
  the host's logins the label every container reads. A relabel of `/home` or of a large tree takes
  long and can break the host's own policy.
- **`label=disable` on every container, as VS Code does under Podman** — a Git URL's Workspace in a
  volume, without host binds, would lose SELinux for nothing. That Workspace holds code nobody on
  the host has read yet.
- **A switch in `customizations.brood`** — the maintainer chose none. A switch that keeps SELinux
  would leave such a Workspace failing. A switch that a Definition sets would let a Git URL's
  Definition lower its own separation.
- **Do nothing** — every Workspace from a host folder fails on Fedora and RHEL with SELinux
  enforcing, and Q-4 fails there.
- **A policy module of Brood's own for the host** — Brood would install SELinux policy as root on
  each host, which the user may not have.
- **Refuse the relabel options** — the Definition is correct for Podman, and the user edits it for
  Brood alone.
- **Relabel as the option asks** — it contradicts clause 5. The folder in the case at hand is
  `~/.claude`, an asset of the threats.
- **Accept the options without a word** — shorter output. A user who relies on the separation that
  `Z` gives would not learn that Brood gives none.
- **Name it only where the engine reports SELinux** — elsewhere the option has no effect, and the
  line is noise. The reading of the file would then depend on the engine, and a later move to
  another host would change what the same file reports.
- **Accept every unknown mount option** — it ends this kind of report for good. An option that
  changes what the container sees, such as a volume's subpath, would be lost unseen (G-9).

## Sources / Prior art

- The `devcontainer` CLI adds `--security-opt label=disable` for Podman on Linux, in `getPodmanArgs`
  of `src/spec-node/singleContainer.ts`, at commit `38106be70f3ae96eb8632ef2f0568e927b454d19`:
  <https://github.com/devcontainers/cli/blob/38106be70f3ae96eb8632ef2f0568e927b454d19/src/spec-node/singleContainer.ts>.
- Podman's Docker-compatible `/info` adds `name=selinux` where SELinux is enabled, in
  `pkg/api/handlers/compat/info.go` at commit `e8bbd38c0b9d8ad34535ec0664f6808e1ffd4080`:
  <https://github.com/containers/podman/blob/e8bbd38c0b9d8ad34535ec0664f6808e1ffd4080/pkg/api/handlers/compat/info.go>.
- Docker's daemon adds `name=selinux` likewise, in `daemon/info.go` at commit
  `923ba4711318c3acb08e43711860b213e441faff`:
  <https://github.com/moby/moby/blob/923ba4711318c3acb08e43711860b213e441faff/daemon/info.go>. It
  turns SELinux off without `selinux-enabled`, in `daemon/daemon_unix.go` at the same commit.
- The Docker API's `SecurityOptions` of `/info` and `SecurityOpt` of a container's host
  configuration, as the crate `bollard-stubs` 1.53.1-rc.29.3.1 documents them.
- Podman's `--security-opt label=disable` and the relabels `:z` and `:Z`:
  <https://docs.podman.io/en/latest/markdown/podman-run.1.html#security-opt-option>.
- The maintainer's observation on Fedora of 2026-12-07, restated in the Context.
- Podman, `podman run --mount`, `relabel`, and `z` and `Z` as its short forms —
  <https://docs.podman.io/en/latest/markdown/podman-run.1.html>. Its parser reads the four on a
  mount: <https://github.com/containers/podman/blob/main/pkg/specgenutil/volumes.go>.
- Docker, *Bind mounts*: "It is not possible to modify the SELinux label using the `--mount` flag" —
  <https://docs.docker.com/engine/storage/bind-mounts/>. Its parser refuses an unknown option:
  <https://github.com/docker/cli/blob/master/opts/mount.go>.
- Dev Container schema, `Mount`: `type`, `source`, and `target`, and no other key —
  <https://github.com/devcontainers/spec/blob/main/schemas/devContainer.base.schema.json>.

## Consequences

- Positive: a Workspace from a host folder starts and writes into its folder on Fedora and RHEL with
  SELinux enforcing (Q-4).
- Positive: Brood changes no label on the host, and `~/.claude` keeps its own.
- Positive: a Workspace without host binds keeps SELinux.
- Positive: a Definition written for Podman on a host with SELinux starts unchanged (Q-4).
- Negative / trade-offs: a process in a Workspace with a host bind runs unconfined by SELinux. A
  process that escapes the container's namespaces meets no SELinux wall on the host. Q-1 holds:
  Brood binds no daemon socket either way.
- Negative / trade-offs: a local folder's Workspace has a host bind almost always. On such a host,
  SELinux then guards nearly no Workspace but a Git URL's in a volume.
- Negative / trade-offs: `Z` asks for a label no other container has. A Workspace with a host bind
  has no separation by SELinux at all. The phases `not-applied` and `selinux-off` say so.
- Negative / trade-offs: each start of such a Definition prints one more line per mount.
- Follow-ups: a switch that keeps SELinux and relabels a bind the user names; a CI measure on a host
  with SELinux enforcing, which no runner offers today.
- Follow-ups: Podman's option `U`, where a project needs it.

## Enforcement

Tests of `brood-core` on the fake Backend, in `crates/brood-core/src/workspace.rs`, cite this ADR
with a `Verifies:` marker:

- with SELinux and a host bind, the Workspace's container gets `label=disable`, and the start names
  the phase `selinux-off`;
- with SELinux and no host bind, the container gets no security option, and no such phase;
- without SELinux, the container gets no security option;
- with SELinux, the helper that clones into a host folder gets `label=disable`.

A unit test of the Docker Backend in `crates/brood-core/src/docker.rs` finds SELinux in
`name=selinux` among the engine's security options, and not in other entries. It cites this ADR with
a `Verifies:` marker too. The unit test
`a_volume_named_by_an_absolute_path_counts_as_a_host_path_and_a_named_one_does_not` in
`crates/brood-core/src/lib.rs` gives a volume named by an absolute path `label=disable`. It keeps
SELinux for a named volume (clause 2).

The engine test `a_workspace_writes_into_its_host_folder_under_selinux` in
`crates/brood-cli/tests/workspaces.rs` writes into a bound host folder where the engine names
SELinux (clause 1). It fails to write there from a container without `label=disable`.
`scripts/check-integration.sh` runs it where the engine names SELinux, and its self-test
`scripts/test-check-integration.sh` checks that it does so for Docker's form and Podman's. The
engine test and the self-test cite this ADR with a `Verifies:` marker.

Unit tests of `brood-devcontainer` in `src/mount.rs` read each of the four options of clause 8 and
refuse each case of clause 11 by name. A test of `brood-core` in `src/workspace.rs` starts a
Workspace with such a mount. It reads the phase `not-applied`, and finds no relabel in what reaches
the engine. Each cites this ADR with a `Verifies:` marker.
