# API-resource-limits-and-host-requirements: Brood applies limits of memory and CPUs from runArgs, and checks the CPUs and memory of hostRequirements against the engine

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace

## Context

A Workspace runs without limits today: an agent that compiles may take every CPU and all the
memory of the host. `docker run` bounds a container by `--memory`, `--memory-swap`, and `--cpus`.
[API-run-args-from-named-list §2](API-run-args-from-named-list.md) names the run arguments Brood
interprets, and these three are not among them.

`hostRequirements` states what a Definition needs of the host: `cpus`, `memory`, `storage`, and
`gpu`.
[API-devcontainer-json-subset-with-features §14](API-devcontainer-json-subset-with-features.md)
accepts it and names it as not acted on. Its Alternatives rejected a check against the host, since
the engine's resources bound a container, not the host's. The engine answers what it offers,
`NCPU` and `MemTotal`, which on macOS and Windows are its virtual machine's. Every project of the
maintainer with a Dev Container asks for 2 CPUs, 8 GB of memory, and 32 GB of storage.

On 2026-12-07 the maintainer chose to add the three flags, and to check `hostRequirements`, with a
warning where the engine offers less.

## Decision

We will apply limits of memory and CPUs from `runArgs`, and check the CPUs and memory of
`hostRequirements` against what the engine offers.

1. **Flags.** The list of
   [API-run-args-from-named-list §2](API-run-args-from-named-list.md) gains three flags, each
   translated to the engine's API:
   - `--memory <size>`, a positive number of bytes, or with a suffix `b`, `k`, `m`, or `g`, the
     last three optionally followed by `b`;
   - `--memory-swap <size>` in the same form, or `-1` for no limit of swap. A size must come
     with `--memory`, and must not be less than it, since it counts memory and swap together;
   - `--cpus <n>`, a positive decimal number of CPUs.
2. **Subset.** `hostRequirements` joins the subset of
   [API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md),
   and leaves its clause 14. Brood reads `cpus` as a positive whole number. It reads `memory` and
   `storage` as a number of bytes, or one with `tb`, `gb`, `mb`, or `kb`, each a power of 1024.
   It reads `gpu` as `true`, `false`, `"optional"`, or an object of `cores` and `memory`. Any
   other key, or a value of another form, must be refused by name.
3. **Not acted on.** `storage` and `gpu` are read and not checked. `brood up` names each in the
   phase `not-applied`, as `hostRequirements.storage` and `hostRequirements.gpu`. A `gpu` of
   `false` asks for nothing and is not named.
4. **Check.** Before `brood up` creates or starts a container, it asks the engine for its CPUs and
   memory. For each of `cpus` and `memory` the engine offers less of, it names the shortfall in
   the phase `host-requirements`, and starts the Workspace all the same. An engine that does not
   answer is not checked.

**Out of scope:**

- limits of I/O, and the rest of `docker run`'s flags of resources;
- checking `storage` and `gpu`;
- refusing a Workspace for a shortfall.

## Latitude

None.

## Alternatives considered

- **Refuse a Workspace whose host falls short** — every 8 GB machine reports a little less than
  8 GiB, so a Definition VS Code starts would fail in Brood.
- **Keep `hostRequirements` as not acted on** — a maintainer would learn of a host too small only
  by what fails.
- **Apply `hostRequirements` as limits** — it states what the Workspace needs at least, not what it
  may use at most.
- **Accept every resource flag of `docker run`** — each needs a translation and a test, and no
  project asks for more than these three.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- `docker run`, *Runtime constraints on resources* —
  <https://docs.docker.com/engine/containers/resource_constraints/>.
- The Dev Container specification, `hostRequirements` —
  <https://containers.dev/implementors/json_reference/#min-host-reqs>.
- Docker Engine API, `GET /info`: `NCPU`, `MemTotal` —
  <https://docs.docker.com/reference/api/engine/>.

## Consequences

- Positive: a Definition bounds what its agents may take of the host.
- Positive: a host too small is named as the Workspace starts, not found by what fails.
- Negative / trade-offs: under rootless Podman a limit applies only where the user's cgroup
  delegates its controller. Under cgroup v2 without it, the runtime refuses to create the
  container. Under cgroup v1, rootless Podman drops the limits with a warning, and Brood does not
  name it.
- Negative / trade-offs: Brood reads fewer forms of a size than `docker run`, such as `1.5g` or
  `4GiB`, and refuses them by name.
- Negative / trade-offs: a host of 8 GB that offers a little less than 8 GiB is named as falling
  short of `"memory": "8gb"`, as the reference implementation names it.
- Follow-ups: checking `storage` against the engine's disk, where a project needs it.

## Enforcement

Tests of `brood-devcontainer` read the three flags and refuse each bad value, and read
`hostRequirements` and refuse a bad key or value. Tests of `brood-core` with the fake Backend name
a shortfall of CPUs and of memory, and the storage not acted on. They skip an engine without an
answer. The engine test of the run arguments reads the limits in the container's cgroup v2. Each
cites this ADR with a `Verifies:` marker.
