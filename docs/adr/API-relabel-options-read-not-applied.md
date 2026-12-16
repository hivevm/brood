# API-relabel-options-read-not-applied: Brood reads the relabel options `z`, `Z`, and `relabel` of a mount, applies none of them, and names each

- **Status:** 🟢 accepted
- **Date:** 2026-12-16
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace

## Context

Brood refuses a mount option it does not read (G-11). On 2026-12-16 `brood up` refused a project on
a host with Podman for this mount:

```text
source=/home/<user>/.claude,target=/home/vscode/.claude,type=bind,z
```

The option asks the engine to relabel the host folder for SELinux, so that a container can read it.
Podman's `--mount` takes `z` and `Z` as short forms of `relabel=shared` and `relabel=private`.
Docker's `--mount` takes none of the four. A Definition with one of them was therefore written for
Podman.

Forces:

- **A relabel is refused already.**
  [SEC-selinux-off-for-host-paths §5](SEC-selinux-off-for-host-paths.md) forbids it. It would
  change the host's files for good, and give the logins a label every container reads.
- **The purpose is met without it.** Where the engine reports SELinux, Brood creates a container
  that binds a host path with `label=disable`
  ([SEC-selinux-off-for-host-paths §1](SEC-selinux-off-for-host-paths.md)). The container then
  reads the folder. Without SELinux, the option has no effect.
- **A refusal helps nobody.** The user removes the option from a file that other tools read too, and
  the Workspace then starts as it would have with it.
- **The subset grows by an accepted ADR** that says how Brood acts on the addition
  ([API-subset-grown-by-accepted-adrs §6](API-subset-grown-by-accepted-adrs.md)).

## Decision

We will accept the relabel options of a mount, leave the host's labels as they are, and name each
such mount in the start.

1. **Options.** A mount in the string form may carry `z`, `Z`, `relabel=shared`, or
   `relabel=private`. These options join the subset of
   [API-subset-grown-by-accepted-adrs §3](API-subset-grown-by-accepted-adrs.md).
   This holds for `mounts`, for `workspaceMount`, and for the `mounts` of a Feature.
2. **Not applied.** Brood must not pass the option to the engine, for a bind and for a volume alike.
   [SEC-selinux-off-for-host-paths](SEC-selinux-off-for-host-paths.md) alone decides how a container
   reaches a host path under SELinux.
3. **Report.** `brood up` and the API's start must name each mount of the Definition with such an
   option in the phase `not-applied`, by its target and the option. A start must do so whether or
   not the engine reports SELinux.
4. **Refusal.** Brood must refuse by name, before any call to the engine:
   - any other value of `relabel`;
   - one of these options on a mount of type `tmpfs`;
   - more than one of these options on the same mount.

   Brood reads two kinds of mount only through the engine, and must refuse them later:
   - a mount in the Definition of a Git URL, which Brood clones through the engine: before the image
     is pulled or built, and before the Workspace's container is created;
   - a Feature's mount: before the Workspace's container is created
     ([API-subset-grown-by-accepted-adrs §11](API-subset-grown-by-accepted-adrs.md)).

**Out of scope:**

- a relabel of any host path;
- the object form of a mount, whose schema has no such key;
- Podman's other options, such as `U`, and the propagation of a bind;
- `--volume` and `--mount` in `runArgs`, which stay refused.

## Latitude

None.

## Alternatives considered

- **Refuse, as today** — the Definition is correct for Podman, and the user edits it for Brood
  alone.
- **Relabel as the option asks** — it contradicts
  [SEC-selinux-off-for-host-paths §5](SEC-selinux-off-for-host-paths.md). The folder in the case at
  hand is `~/.claude`, which that ADR names as an asset.
- **Accept without a word** — shorter output. A user who relies on the separation that `Z` gives
  would not learn that Brood gives none.
- **Name it only where the engine reports SELinux** — elsewhere the option has no effect, and the
  line is noise. The reading of the file would then depend on the engine, and a later move to
  another host would change what the same file reports.
- **Accept every unknown mount option** — it ends this kind of report for good. An option that
  changes what the container sees, such as a volume's subpath, would be lost unseen (G-11).

## Sources / Prior art

- Podman, `podman run --mount`, `relabel`, and `z` and `Z` as its short forms —
  <https://docs.podman.io/en/latest/markdown/podman-run.1.html>. Its parser reads the four on a
  mount: <https://github.com/containers/podman/blob/main/pkg/specgenutil/volumes.go>.
- Docker, *Bind mounts*: "It is not possible to modify the SELinux label using the `--mount`
  flag" — <https://docs.docker.com/engine/storage/bind-mounts/>. Its parser refuses an unknown
  option: <https://github.com/docker/cli/blob/master/opts/mount.go>.
- Dev Container schema, `Mount`: `type`, `source`, and `target`, and no other key —
  <https://github.com/devcontainers/spec/blob/main/schemas/devContainer.base.schema.json>.

## Consequences

- Positive: a Definition written for Podman on a host with SELinux starts unchanged (Q-4).
- Positive: the host's labels stay as they are, the logins' included.
- Negative / trade-offs: `Z` asks for a label no other container has. A Workspace with a host bind
  has no separation by SELinux at all. The phases `not-applied` and `selinux-off` say so.
- Negative / trade-offs: each start of such a Definition prints one more line per mount.
- Follow-ups: Podman's option `U`, where a project needs it.

## Enforcement

Unit tests of `brood-devcontainer` in `src/mount.rs` read each of the four options and refuse each
case of clause 4 by name. A test of `brood-core` in `src/workspace.rs` starts a Workspace with such
a mount. It reads the phase `not-applied`, and finds no relabel in what reaches the engine. Each
cites this ADR with a `Verifies:` marker.
