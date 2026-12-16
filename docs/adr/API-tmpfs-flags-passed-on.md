# API-tmpfs-flags-passed-on: Brood passes the flags `rw`, `exec`, `suid`, `dev`, and their opposites of a `--tmpfs` run argument to the engine

- **Status:** 🟡 proposed
- **Date:** 2026-12-16
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace

## Context

Brood reads `mode` and `size` of a `--tmpfs` run argument and refuses every other option by name
([API-run-args-and-host-requirements §2](API-run-args-and-host-requirements.md)). That ADR leaves
the other options out of its scope, for a later decision. On 2026-12-16 `brood up` refused a
project for this argument:

```text
--tmpfs /tmp:rw,exec,nosuid,nodev,mode=1777
```

Forces:

- **The option changes what runs.** Docker mounts such a tmpfs with `noexec`, `nosuid`, and
  `nodev` where the argument names no opposite. Podman documents the same. A build that starts a
  program it wrote to `/tmp` therefore fails without `exec`. An option dropped in silence, or only
  named, gives a Workspace that starts and then fails.
- **The host stays closed.** A tmpfs holds memory of the container and no path of the host. The
  flags give it at most what the container's root filesystem allows already (Q-1).
- **The engines differ on a contradiction.** For `exec,noexec` Docker takes the last one without a
  word, and Podman refuses the container.
- **The engines differ on further options.** Docker takes `noatime`, `nr_inodes`, and some twenty
  more. Podman's parser refuses several of them, `nr_inodes` among them.

## Decision

We will read eight flags of a `--tmpfs` run argument besides `mode` and `size`, and pass them to
the engine.

1. **Flags.** Brood must interpret `rw`, `ro`, `exec`, `noexec`, `suid`, `nosuid`, `dev`, and
   `nodev` among the options of `--tmpfs`. It must pass each to the engine as the Definition
   writes it.
2. **Defaults.** Where the Definition names neither flag of a pair, Brood must add none. The
   engine's own default then holds.
3. **Contradiction.** The pairs are `rw` and `ro`, `exec` and `noexec`, `suid` and `nosuid`, and
   `dev` and `nodev`. Brood must refuse an argument that names more than one flag of a pair, or
   one flag twice. The message names the flags.
4. **Refusal.** Brood must refuse every other option by name, as
   [API-run-args-and-host-requirements §2](API-run-args-and-host-requirements.md) says. The message
   must list the options Brood reads. Both refusals come before the image is pulled or built.

**Out of scope:**

- the further options of a tmpfs, such as `uid`, `gid`, `noatime`, and `nr_inodes`;
- these flags on a tmpfs in `mounts`, whose form has no such key;
- other run arguments, such as `--security-opt` and `--userns`, which stay refused.

## Latitude

None.

## Alternatives considered

- **Refuse, as today** — the Definition is correct for Docker and Podman. Without the argument
  `/tmp` lies on the container's disk, which the project chose against.
- **Read the flags and name them as not applied**, as Brood does for a relabel option — a relabel
  is not needed in Brood, but a missing `exec` breaks the build in `/tmp`.
- **Accept only `exec`, and drop the rest as defaults** — `rw`, `nosuid`, and `nodev` are the
  defaults today. The reading would then rest on defaults that each engine may change.
- **Pass every option on unread** — the engine would refuse an unknown one only after the image is
  pulled, in its own words, and the engines accept different sets (G-11).
- **Let the last flag of a pair win, as Docker does** — the same file would start on Docker and
  fail on Podman (Q-4).
- **Supersede API-run-args-and-host-requirements** — all its other clauses stay as they are, and it
  leaves this question open by name.

## Sources / Prior art

Read on 2026-12-16:

- Docker, *tmpfs mounts*, the options of `--tmpfs`: <https://docs.docker.com/engine/storage/tmpfs/>.
  Its table does not name `noexec`, `nosuid`, and `nodev` as defaults.
- Docker's daemon puts the three before the user's options, and the last of a pair wins:
  <https://github.com/moby/moby/blob/master/daemon/oci_linux.go>. The options it knows:
  <https://github.com/moby/sys/blob/main/mount/flags_unix.go>.
- Podman, `podman run --tmpfs`, the defaults `rw,noexec,nosuid,nodev`:
  <https://docs.podman.io/en/latest/markdown/podman-run.1.html>.
- Podman's parser of mount options refuses a second flag of a pair and an option it does not know:
  <https://github.com/containers/podman/blob/main/pkg/util/mount_opts.go>. That its API passes a
  tmpfs through this parser was not confirmed in the source.

## Consequences

- Positive: the project starts with a `/tmp` that runs programs, as under `docker run`.
- Positive: a contradiction reads the same on each engine, before an image is pulled.
- Negative / trade-offs: a Definition can give a tmpfs `suid` and `dev`. The container's other
  limits still hold, as they do for its root filesystem.
- Negative / trade-offs: an argument that names one flag twice starts under Docker and not in Brood.
- Follow-ups: further options of a tmpfs, where a project needs them.

## Enforcement

Unit tests of `brood-devcontainer` in `tests/definition.rs` read each of the eight flags. They
refuse each pair, a flag named twice, and an unknown option by name. A test of `brood-core` in
`src/workspace.rs` finds the flags as written in what reaches the engine. An engine test in
`crates/brood-cli/tests/workspaces.rs` starts a Workspace with `exec` on a tmpfs and runs a program
from it. Each cites this ADR with a `Verifies:` marker.
