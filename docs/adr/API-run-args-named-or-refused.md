# API-run-args-named-or-refused: Brood applies a named list of run arguments, names those it reads and leaves out, and refuses the rest

- **Status:** 🟢 accepted
- **Date:** 2026-12-18
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace

## Context

`runArgs` in `devcontainer.json` is a list of arguments of `docker run`. Six projects of the
maintainer use it, with five flags:

- `--add-host=host.docker.internal:host-gateway`, so that the Workspace reaches the host;
- `--network=host`;
- `--pids-limit=8192`;
- `--hostname=HiveVM`;
- `--tmpfs /tmp:mode=1777`.

A seventh project mounts a tmpfs with the option `tmpfs-mode` in `mounts`. Later, a project gave its
tmpfs `rw,exec,nosuid,nodev,mode=1777`, and one passed `--security-opt label=disable`.
Brood refuses every property and every run argument outside its subset
([API-definition-subset-grown-by-adrs §3](API-definition-subset-grown-by-adrs.md), G-9).

Forces:

- **Some flags open the host to the Workspace.** `docker run` has more than a hundred flags,
  `--privileged`, `--volume /var/run/docker.sock:…`, and `--pid=host` among them. Brood gives no
  Workspace a way to the engine (Q-1). It cannot hold that for a list it hands to the engine unread.
- **Each flag is translated in any case.** Brood creates containers through the engine's API, not
  the CLI ([ARC-backends-open-to-new-operations](ARC-backends-open-to-new-operations.md)).
- **The host's network is shared whole.** A process in a Workspace with `--network=host` reaches
  each port on the host's loopback, a container daemon's TCP port included, where one listens there.
  Brood forwards no found port of such a Workspace
  ([API-daemon-exposes-app-ports §5](API-daemon-exposes-app-ports.md)).
- **A Workspace without limits takes the host.** An agent that compiles can take every CPU and all
  the memory. `docker run` bounds a container by `--memory`, `--memory-swap`, and `--cpus`, and G-12
  asks that these limits hold.
- **A flag of a tmpfs changes what runs.** Docker mounts such a tmpfs with `noexec`, `nosuid`, and
  `nodev` where the argument names no opposite, and Podman documents the same. A build that starts a
  program it wrote to `/tmp` fails without `exec`. A tmpfs holds memory of the container and no path
  of the host, so its flags give it at most what the container's root filesystem allows already.
- **The engines differ on the options of a tmpfs.** For `exec,noexec` Docker takes the last one
  without a word, and Podman refuses the container. Docker takes `noatime`, `nr_inodes`, and some
  twenty more, of which Podman refuses several.
- **The purpose of `label=disable` is met without it.** Where the engine reports SELinux, Brood
  already creates a container that mounts a host path so
  ([SEC-selinux-off-and-no-relabel §1](SEC-selinux-off-and-no-relabel.md)).
- **A Definition must not lower its own separation.** The threats trust a Git URL's Definition with
  nothing beyond its own Workspace, and `seccomp=unconfined` takes a wall away. Brood accepts
  `securityOpt` of a Feature, does not apply it, and names it
  ([API-definition-subset-grown-by-adrs §11](API-definition-subset-grown-by-adrs.md)).

On 2026-12-18 the maintainer chose to accept `--security-opt` without its effect, and to keep
refusing the other flags that Brood does not apply.

## Decision

We will apply a named list of run arguments, limits of resources among them, read `--security-opt`
without applying it, and refuse every other.

1. **Subset.** `runArgs` is in the subset of
   [API-definition-subset-grown-by-adrs §3](API-definition-subset-grown-by-adrs.md), as a list of
   strings. A flag takes its value after `=` or as the next element. Variables are substituted in
   each element, as clause 4 of that ADR says.
2. **The list.** Brood must interpret these flags:
   - `--add-host <name>:<address>`, where the address is an IP address or `host-gateway`. The
     container's hosts file gets the line.
   - `--network host`. Brood must refuse any other network by name.
   - `--pids-limit <n>`, a positive number, or `-1` for none.
   - `--hostname <name>`.
   - `--tmpfs <path>[:<options>]`. Of the options, separated by commas, Brood must interpret `mode`
     in octal, `size` in bytes or with a suffix `k`, `m`, or `g`, and the flags of clause 7. Brood
     must refuse any other option by name, and the message must list the options Brood reads.
   - the flags of clause 6;
   - `--security-opt <value>`, which clause 8 reads and does not apply.
3. **Refusal.** Brood must refuse every other run argument before any call to the engine. The
   message names each such argument, as a property outside the subset is named.
4. **Host network.** A Workspace with `--network host` starts, and `brood up` names it in a phase of
   its own: the Workspace shares the host's network. A tool that starts it, the API included, shows
   that phase.
5. **Tmpfs options.** In `mounts`, a mount of type `tmpfs` may name `tmpfs-mode` in octal and
   `tmpfs-size` as in clause 2. Brood must refuse either option on another type of mount.
6. **Flags of resources.** The list of clause 2 holds three more flags, each translated to the
   engine's API:
   - `--memory <size>`, a positive number of bytes, or with a suffix `b`, `k`, `m`, or `g`, the last
     three optionally followed by `b`;
   - `--memory-swap <size>` in the same form, or `-1` for no limit of swap. A size must come with
     `--memory`, and must not be less than it, since it counts memory and swap together;
   - `--cpus <n>`, a positive decimal number of CPUs.
7. **Flags of a tmpfs.** Brood must interpret `rw`, `ro`, `exec`, `noexec`, `suid`, `nosuid`, `dev`,
   and `nodev` among the options of `--tmpfs`, and pass each to the engine as the Definition writes
   it.
   - Where the Definition names neither flag of a pair, Brood must add none. The engine's own
     default then holds.
   - The pairs are `rw` and `ro`, `exec` and `noexec`, `suid` and `nosuid`, and `dev` and `nodev`.
     Brood must refuse an argument that names more than one flag of a pair, or one flag twice. The
     message names the flags.
   - This refusal, and that of an unknown option, come before the image is pulled or built.
8. **Security options.** Brood must read `--security-opt <value>` in both forms of clause 1, any
   number of times, and refuse the flag without a value.
   - Brood must not pass the value to the engine, whatever it is.
     [SEC-selinux-off-and-no-relabel](SEC-selinux-off-and-no-relabel.md) alone decides where a
     container gets `label=disable`.
   - `brood up` and the API's start must name each value in the phase `not-applied`, whether or not
     the engine reports SELinux.

**Out of scope:**

- every other flag of `docker run`, such as `--privileged`, `--cap-add`, `--device`, `--userns`, or
  `--gpus`;
- limits of I/O, and the rest of `docker run`'s flags of resources;
- networks other than the host's, such as one a Compose file would name;
- the further options of a tmpfs, such as `uid`, `gid`, `noatime`, and `nr_inodes`;
- the flags of clause 7 on a tmpfs in `mounts`, whose form has no such key;
- applying any security option a Definition asks for.

## Latitude

None.

## Alternatives considered

- **Hand `runArgs` to the engine as written** — Brood creates containers through the API, which
  takes no arguments of `docker run`. A list passed unread could also hold `--privileged` or the
  engine's socket (Q-1).
- **Keep refusing `runArgs`, and move the projects to properties** — no property of
  `devcontainer.json` names an extra host, a host network, a limit of processes, or a hostname.
- **Refuse `--network host`** — two projects need it, and forwards already treat it. Named in a
  phase, the user sees what the Workspace shares.
- **Apply `--network host` without a word** — the user would not see that the Workspace reaches the
  host's loopback.
- **Accept every resource flag of `docker run`** — each needs a translation and a test, and no
  project asks for more than the three of clause 6.
- **Refuse the flags of a tmpfs, and read `mode` and `size` alone** — an earlier decision did. It
  did not stand: the Definition is correct for Docker and Podman, and without the argument `/tmp`
  lies on the container's disk, which the project chose against.
- **Read the flags and name them as not applied**, as Brood does for a relabel option — a relabel is
  not needed in Brood, but a missing `exec` breaks the build in `/tmp`.
- **Accept only `exec`, and drop the rest as defaults** — `rw`, `nosuid`, and `nodev` are the
  defaults today. The reading would then rest on defaults that each engine may change.
- **Pass every option on unread** — the engine would refuse an unknown one only after the image is
  pulled, in its own words, and the engines accept different sets (G-9).
- **Let the last flag of a pair win, as Docker does** — the same file would start on Docker and fail
  on Podman (Q-4).
- **Refuse `--security-opt`** — the user edits a file that VS Code reads too, and the Workspace then
  starts as it would have with the argument.
- **Accept `label=disable` alone** — the narrowest form, and the one a project needs. A debugger's
  `seccomp=unconfined` would be refused here and accepted from a Feature.
- **Apply the value of `--security-opt`** — a Git URL's Definition would turn off seccomp or SELinux
  for itself.
- **Accept every unknown run argument** — a container that needs `--device` would start and fail
  later. A flag without a value could not be told from one with a value.
- **Accept `--security-opt` without a word** — a user who asks for `no-new-privileges` would not
  learn that the container lacks it.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record:

- The Dev Container JSON reference, `runArgs` and `mounts`:
  <https://containers.dev/implementors/json_reference/>.
- The flags of `docker run`, `--security-opt` among them:
  <https://docs.docker.com/reference/cli/docker/container/run/>.
- `docker run`, *Runtime constraints on resources*:
  <https://docs.docker.com/engine/containers/resource_constraints/>.
- The Docker Engine API, the fields of a container's creation, `ExtraHosts`, `NetworkMode`,
  `PidsLimit`, `Hostname`, `Tmpfs`, and the limits: <https://docs.docker.com/reference/api/engine/>.

Read on 2026-12-16 for the flags of a tmpfs:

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

- Positive: the projects that name one of these arguments start in Brood.
- Positive: every run argument Brood applies is one it read and tests.
- Positive: a Definition bounds what its agents may take of the host.
- Positive: a contradiction reads the same on each engine, before an image is pulled.
- Positive: a program runs from a `/tmp` that the Definition mounts with `exec`, as under
  `docker run`.
- Positive: a Definition written for VS Code under Podman or SELinux starts unchanged.
- Positive: no Definition changes the confinement of its container.
- Negative: a definition with a flag outside the list is refused, though VS Code would start it.
- Negative: `host-gateway` needs an engine that knows it; an older Podman fails the creation with
  its own message.
- Negative: a Workspace on the host's network reaches the host's loopback; Brood names it and does
  not prevent it.
- Negative / trade-offs: under rootless Podman a limit applies only where the user's cgroup
  delegates its controller. Under cgroup v2 without it, the runtime refuses to create the container.
  Under cgroup v1, rootless Podman drops the limits with a warning, and Brood does not name it.
- Negative / trade-offs: Brood reads fewer forms of a size than `docker run`, such as `1.5g` or
  `4GiB`, and refuses them by name.
- Negative / trade-offs: a Definition can give a tmpfs `suid` and `dev`. The container's other
  limits still hold, as they do for its root filesystem.
- Negative / trade-offs: an argument that names one flag twice starts under Docker and not in Brood.
- Negative / trade-offs: a value that confines more, such as `no-new-privileges` or a seccomp
  profile, is not applied either. The container is then less confined than its Definition asks. The
  phase `not-applied` names it.
- Negative / trade-offs: a program that needs `seccomp=unconfined` fails in the Workspace.
- Follow-ups: more flags of the list, where a project needs them.
- Follow-ups: further options of a tmpfs, where a project needs them.
- Follow-ups: applying the values that only confine more, where a project needs them.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- The unit tests of `brood-devcontainer` in `tests/definition.rs` read each flag of clause 2 in both
  forms, and substitute variables in it. They refuse another flag, another network, and an unknown
  tmpfs option by name.
- They read `tmpfs-mode` and `tmpfs-size` of a tmpfs mount, and refuse them on a bind mount. They
  read the three flags of clause 6 and refuse each bad value.
- They read each of the eight flags of clause 7, and refuse each pair and a flag named twice. They
  read `--security-opt` in both forms and repeated, and refuse it without a value.
- The unit tests of `brood-core` in `src/docker.rs` and `src/workspace.rs` check that the container
  the fake Backend creates carries each argument, the flags of a tmpfs as written. They check that
  `brood up` names the host network. They find each security option in the phase `not-applied`, and
  none in what reaches the engine.
- An engine test in `crates/brood-cli/tests/workspaces.rs` starts a Workspace with `--add-host` to
  `host-gateway`, `--hostname`, and `--tmpfs` with a mode. It reads each in the container, and reads
  the limits in the container's cgroup v2. Another runs a program from a tmpfs with `exec`.
