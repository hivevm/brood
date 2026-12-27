# API-host-requirements-checked-not-enforced: Brood checks hostRequirements against the engine, names what falls short, and starts the Workspace all the same

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace

## Context

`hostRequirements` in `devcontainer.json` states what a Definition needs of the host: `cpus`,
`memory`, `storage`, and `gpu`. Every project of the maintainer with a Dev Container asks for 2
CPUs, 8 GB of memory, and 32 GB of storage. `brood up` names a shortfall of CPUs or memory and
starts the Workspace (G-12).

The engine's resources bound a container, not the host's. The engine answers what it offers, `NCPU`
and `MemTotal`. For an engine in a virtual machine these are the virtual machine's.

## Decision

We will read `hostRequirements`, check its CPUs and memory against the engine, and name a shortfall
without refusing the start.

1. **`hostRequirements`.** `hostRequirements` is in the subset of
   [API-definition-subset-grown-by-adrs §3](API-definition-subset-grown-by-adrs.md), and not among
   the properties not acted on of its clause 14.
   - Brood reads `cpus` as a positive whole number.
   - It reads `memory` and `storage` as a number of bytes, or one with `tb`, `gb`, `mb`, or `kb`,
     each a power of 1024.
   - It reads `gpu` as `true`, `false`, `"optional"`, or an object of `cores` and `memory`.
   - Brood must refuse any other key, or a value of another form, by name.
2. **Not acted on.** Brood reads `storage` and `gpu` and does not check them. `brood up` names each
   in the phase `not-applied`, as `hostRequirements.storage` and `hostRequirements.gpu`. A `gpu` of
   `false` asks for nothing and is not named.
3. **Check.** Before `brood up` creates or starts a container, it asks the engine for its CPUs and
   memory. For each of `cpus` and `memory` the engine offers less of, `brood up` names the shortfall
   in the phase `host-requirements`, and starts the Workspace all the same. Brood does not check an
   engine that does not answer.

**Out of scope:**

- checking `storage` and `gpu`;
- refusing a Workspace for a shortfall;
- limits on what a Workspace may use, which
  [API-run-args-named-or-refused §6](API-run-args-named-or-refused.md) decides.

## Latitude

None.

## Alternatives considered

- **Refuse a Workspace whose host falls short** — every 8 GB machine reports a little less than 8
  GiB, so a Definition VS Code starts would fail in Brood.
- **Keep `hostRequirements` as not acted on** — a maintainer would learn of a host too small only by
  what fails.
- **Check `hostRequirements` against the host** — the engine's resources bound a container, and an
  engine in a virtual machine offers less than its host.
- **Apply `hostRequirements` as limits** — it states what the Workspace needs at least, not what it
  may use at most.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record:

- The Dev Container JSON reference, `hostRequirements`, and its section on the minimal host
  requirements: <https://containers.dev/implementors/json_reference/#min-host-reqs>.
- The Docker Engine API, `GET /info` with `NCPU` and `MemTotal`:
  <https://docs.docker.com/reference/api/engine/>.

## Consequences

- Positive: a host too small is named as the Workspace starts, not found by what fails.
- Negative / trade-offs: a host of 8 GB that offers a little less than 8 GiB is named as falling
  short of `"memory": "8gb"`, as the reference implementation names it.
- Follow-ups: checking `storage` against the engine's disk, where a project needs it.

## Enforcement

Each test cites this ADR with a `Verifies:` marker. The tests of `brood-devcontainer` in
`src/host_requirements.rs` and `tests/features.rs` read `hostRequirements`
and refuse a bad key or value (clause 1). The unit tests of `brood-core` in `src/workspace.rs` use
the fake Backend. They name a shortfall of CPUs and of memory, and the storage not acted on
(clauses 2 and 3). They skip an engine without an answer.
