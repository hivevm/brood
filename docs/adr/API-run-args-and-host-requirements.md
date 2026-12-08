# API-run-args-and-host-requirements: Brood applies the run arguments of a named list with limits of memory and CPUs, and the options of a tmpfs mount, and checks hostRequirements against the engine

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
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

A seventh project mounts a tmpfs with the option `tmpfs-mode` in `mounts`. Brood refuses every
property outside the subset of
[API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md),
and every mount option it does not read (G-11).

`docker run` has more than a hundred flags. Some open the host to the Workspace:
`--privileged`, `--volume /var/run/docker.sock:…`, `--pid=host`. Brood keeps the engine's socket
out of each Workspace (Q-1). It cannot do so for a list it hands to the engine unread. Brood
creates containers through the engine's API, not the CLI
([ARC-backends-start-containers](ARC-backends-start-containers.md)). Each flag must be translated
to a field of that API in any case.

`--network=host` gives the Workspace the host's network. A process in it reaches each port on the
host's loopback, a container daemon's TCP port included, where one listens there. Brood forwards
no found port of a Workspace on the host's network
([API-forwards-held-by-daemon §5](API-forwards-held-by-daemon.md)).

A Workspace without limits lets an agent that compiles take every CPU and all the memory of the
host. `docker run` bounds a container by `--memory`, `--memory-swap`, and `--cpus`. The system
starts the container under the limits its run arguments give (G-23).

`hostRequirements` states what a Definition needs of the host: `cpus`, `memory`, `storage`, and
`gpu`. The engine's resources bound a container, not the host's. The engine answers what it
offers, `NCPU` and `MemTotal`, which on macOS and Windows are its virtual machine's. Every project
of the maintainer with a Dev Container asks for 2 CPUs, 8 GB of memory, and 32 GB of storage.
`brood up` names a shortfall of CPUs or memory and starts the Workspace (G-23).

## Decision

We will apply a named list of run arguments, limits of resources among them, refuse every
other, and check `hostRequirements` against the engine.

1. **Subset.** `runArgs` is in the subset of
   [API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md),
   as a list of strings. A flag takes its value after `=` or as the next element. Variables are
   substituted in each element, as clause 4 of that ADR says.
2. **The list.** Brood must interpret these flags:
   - `--add-host <name>:<address>`, where the address is an IP address or `host-gateway`. The
     container's hosts file gets the line.
   - `--network host`. Brood must refuse any other network by name.
   - `--pids-limit <n>`, a positive number, or `-1` for none.
   - `--hostname <name>`.
   - `--tmpfs <path>[:<options>]`. Of the options, separated by commas, Brood must interpret
     `mode` in octal and `size` in bytes, or with a suffix `k`, `m`, or `g`. Brood must refuse any
     other option by name.
   - the flags of clause 6.
3. **Refusal.** Brood must refuse every other run argument before any call to the engine. The
   message names each such argument, as a property outside the subset is named.
4. **Host network.** A Workspace with `--network host` starts, and `brood up` names it in a phase
   of its own: the Workspace shares the host's network. A tool that starts it, the API included,
   shows that phase.
5. **Tmpfs options.** In `mounts`, a mount of type `tmpfs` may name `tmpfs-mode` in octal and
   `tmpfs-size` as in clause 2. Brood must refuse either option on another type of mount.
6. **Flags of resources.** The list of clause 2 holds three more flags, each translated to the
   engine's API:
   - `--memory <size>`, a positive number of bytes, or with a suffix `b`, `k`, `m`, or `g`, the
     last three optionally followed by `b`;
   - `--memory-swap <size>` in the same form, or `-1` for no limit of swap. A size must come
     with `--memory`, and must not be less than it, since it counts memory and swap together;
   - `--cpus <n>`, a positive decimal number of CPUs.
7. **`hostRequirements`.** `hostRequirements` is in the subset of
   [API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md),
   and not among the properties not acted on of its clause 14.
   - Brood reads `cpus` as a positive whole number.
   - It reads `memory` and `storage` as a number of bytes, or one with `tb`, `gb`, `mb`, or `kb`,
     each a power of 1024.
   - It reads `gpu` as `true`, `false`, `"optional"`, or an object of `cores` and `memory`.
   - Brood must refuse any other key, or a value of another form, by name.
8. **Not acted on.** Brood reads `storage` and `gpu` and does not check them. `brood up` names
   each in the phase `not-applied`, as `hostRequirements.storage` and `hostRequirements.gpu`. A
   `gpu` of `false` asks for nothing and is not named.
9. **Check.** Before `brood up` creates or starts a container, it asks the engine for its CPUs and
   memory. For each of `cpus` and `memory` the engine offers less of, `brood up` names the
   shortfall in the phase `host-requirements`, and starts the Workspace all the same. Brood does
   not check an engine that does not answer.

**Out of scope:**

- every other flag of `docker run`, such as `--privileged`, `--cap-add`, `--device`, or `--gpus`;
- limits of I/O, and the rest of `docker run`'s flags of resources;
- networks other than the host's, such as one a Compose file would name;
- other options of a tmpfs, such as `noexec`;
- checking `storage` and `gpu`;
- refusing a Workspace for a shortfall.

## Latitude

None.

## Alternatives considered

- **Hand `runArgs` to the engine as written** — Brood creates containers through the API, which
  takes no arguments of `docker run`. A list passed unread could also hold
  `--privileged` or the engine's socket (Q-1).
- **Keep refusing `runArgs`, and move the projects to properties** — no property of
  `devcontainer.json` names an extra host, a host network, a limit of processes, or a hostname.
- **Refuse `--network host`** — two projects need it, and forwards already treat it. Named in a
  phase, the user sees what the Workspace shares.
- **Apply `--network host` without a word** — the user would not see that the Workspace reaches
  the host's loopback.
- **Accept every resource flag of `docker run`** — each needs a translation and a test, and no
  project asks for more than the three of clause 6.
- **Refuse a Workspace whose host falls short** — every 8 GB machine reports a little less than
  8 GiB, so a Definition VS Code starts would fail in Brood.
- **Keep `hostRequirements` as not acted on** — a maintainer would learn of a host too small only
  by what fails.
- **Check `hostRequirements` against the host** — the engine's resources bound a container, and
  on macOS and Windows they are those of its virtual machine.
- **Apply `hostRequirements` as limits** — it states what the Workspace needs at least, not what it
  may use at most.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- The Dev Container JSON reference, `runArgs`, `mounts`, and `hostRequirements`:
  <https://containers.dev/implementors/json_reference/>, and its section on the minimal host
  requirements: <https://containers.dev/implementors/json_reference/#min-host-reqs>.
- The flags of `docker run`: <https://docs.docker.com/reference/cli/docker/container/run/>.
- `docker run`, *Runtime constraints on resources*:
  <https://docs.docker.com/engine/containers/resource_constraints/>.
- The Docker Engine API, the fields of a container's creation, `ExtraHosts`, `NetworkMode`,
  `PidsLimit`, `Hostname`, `Tmpfs`, and the limits, and `GET /info` with `NCPU` and `MemTotal`:
  <https://docs.docker.com/reference/api/engine/>.
- The tmpfs options of a mount: <https://docs.docker.com/engine/storage/tmpfs/>.

## Consequences

- Positive: the six projects with `runArgs`, and the one with `tmpfs-mode`, start in Brood.
- Positive: every run argument Brood applies is one it read and tests.
- Positive: a Definition bounds what its agents may take of the host.
- Positive: a host too small is named as the Workspace starts, not found by what fails.
- Negative: a definition with a flag outside the list is refused, though VS Code would start it.
- Negative: `host-gateway` needs an engine that knows it; an older Podman fails the creation
  with its own message.
- Negative: a Workspace on the host's network reaches the host's loopback; Brood names it and
  does not prevent it.
- Negative / trade-offs: under rootless Podman a limit applies only where the user's cgroup
  delegates its controller. Under cgroup v2 without it, the runtime refuses to create the
  container. Under cgroup v1, rootless Podman drops the limits with a warning, and Brood does not
  name it.
- Negative / trade-offs: Brood reads fewer forms of a size than `docker run`, such as `1.5g` or
  `4GiB`, and refuses them by name.
- Negative / trade-offs: a host of 8 GB that offers a little less than 8 GiB is named as falling
  short of `"memory": "8gb"`, as the reference implementation names it.
- Follow-ups: more flags of the list, where a project needs them.
- Follow-ups: checking `storage` against the engine's disk, where a project needs it.

## Enforcement

The unit tests of `brood-devcontainer` in `tests/definition.rs` read each flag of clause 2 in
both forms, and substitute variables in it. They refuse another flag, another network, and an
unknown tmpfs option by name. They read `tmpfs-mode` and `tmpfs-size` of a tmpfs mount, and
refuse them on a bind mount. They read the three flags of clause 6 and refuse each bad value.
The tests in `src/host_requirements.rs`, `tests/definition.rs`, and `tests/features.rs` read
`hostRequirements` and refuse a bad key or value. The unit tests of `brood-core` in
`src/docker.rs` and `src/workspace.rs` check that the container the fake Backend creates carries
each argument. They check that `brood up` names the host network. With the fake Backend, they
name a shortfall of CPUs and of memory, and the storage not acted on. They skip an engine
without an answer. An engine test in `crates/brood-cli/tests/workspaces.rs` starts a Workspace with
`--add-host` to `host-gateway`, `--hostname`, and `--tmpfs` with a mode. It reads each in the
container, and reads the limits in the container's cgroup v2. Each cites the ADR it verifies
with a `Verifies:` marker.
