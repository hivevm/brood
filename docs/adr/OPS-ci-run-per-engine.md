# OPS-ci-run-per-engine: CI runs the check runner once without an engine and once on each engine Brood is tested on, each run a required check of its own

- **Status:** 🟡 proposed
- **Date:** 2026-12-16
- **Deciders:** Brood maintainers
- **Applies to:** `.github/workflows/`, `scripts/check-all.sh`, the required checks named in `CONTRIBUTING.md`
- **Narrows:** NUC-host-is-an-adapter §4, NUC-checks-are-bash §5

## Context

The template's release v0.13.3 runs its checks in one CI job that calls `scripts/check-all.sh`
([NUC-host-is-an-adapter §4](NUC-host-is-an-adapter.md)). The required checks name that job
([NUC-checks-are-bash §5](NUC-checks-are-bash.md)). Its check refuses each workflow whose job runs
another script. A project may make that one job a matrix.

Brood's accepted ADRs name four checks of `checks.yml` that its required checks hold:

- `build` ([OPS-rust-workspace-with-cargo §4](OPS-rust-workspace-with-cargo.md));
- `integration`, on Docker
  ([OPS-engine-tests-only-in-ci §4](OPS-engine-tests-only-in-ci.md));
- `podman`, with an entry each for rootful and rootless, and `kiri`
  ([ARC-host-ids-gated-per-engine §8](ARC-host-ids-gated-per-engine.md)).

Until now, three of them called `scripts/check-integration.sh` with options of their own. The
template's five checks `docs`, `traceability`, `devcontainer`, `sensors`, and `shell` stood beside
them.

Forces:

- **The names are decided.** A matrix reports `checks (<entry>)`, so it would need three superseding
  ADRs.
- **The engines differ in their setup.** Podman serves its API from a command, and Kiri is installed
  from a package. A matrix would put each step behind a condition.
- **The runner knows no options for one check.** What a job sets has to reach the integration check
  through the environment.
- **A slow check beside others.** The engine tests start containers and wait for them.
- **Narrowing or contradiction.** Four jobs are neither one job nor a matrix, and a project that
  contradicts a base clause forks the template
  ([NUC-base-is-fixed §1](NUC-base-is-fixed.md)). This decision departs from the number of jobs
  alone. Each job calls the runner with the range, sets its toolchain up as steps, and is a required
  check. The base rejects jobs by group because their lists need to be kept in agreement. Here each
  job runs the one list. The base accepts the cost of a run per entry with its matrix.
  - For a narrowing: [NUC-checks-are-bash §8](NUC-checks-are-bash.md) says "narrows" of a project
    that replaces the template's scripts by a binary. The base thus uses the word for a departure.
  - Against it: the template's catalogue entry *Toolchain* says "The project adds no job".

## Decision

We will run `scripts/check-all.sh` in the CI checks `build`, `integration`, `podman`, and `kiri`,
each with its engine, and run no other script there.

1. **Runs.** Each of the four must call the runner with the range of the pull request. Each check
   run of them must be a required check of `CONTRIBUTING.md`. `build` takes the place of the
   template's `checks`.
   - `build` runs without an engine.
   - `integration` runs on the Docker of the CI machine.
   - `podman` runs on rootful and on rootless Podman.
   - `kiri` runs on Kiri.
2. **Options.** The runner must hand the words of `BROOD_INTEGRATION` to
   `scripts/check-integration.sh` as its options. `integration` sets `--require-engine`. `podman`
   and `kiri` set `--require-engine --checklist`. Without the variable, the engine tests skip where
   no engine answers.
3. **Alone beside an engine.** `integration`, `podman`, and `kiri` must set `CHECK_ALL_JOBS` to 1,
   so that the runner runs one check at a time. A local run beside an engine keeps its default.
4. **Idle test.** `.github/workflows/idle-tunnel.yml` must gate no pull request. The runner must
   name it as no gate, as it names the release workflow.

**Out of scope:**

- what the engine tests decide, and when they run locally;
- the release workflow.

## Latitude

None.

## Alternatives considered

- **One job with a matrix `checks (<engine>)`** — it needs no narrowing. The names of the required
  checks change, and three accepted ADRs name the old ones.
- **`checks` beside the four** — it keeps the template's name. `build` and `checks` would run the
  same.
- **Only the integration check beside an engine, as before** — the shortest runs. The template's
  check refuses it, since CI calls the runner and no script beside it.
- **The engines in a workflow that is no gate** — the runner then may run one script alone.
  [ARC-host-ids-gated-per-engine §8](ARC-host-ids-gated-per-engine.md) requires these checks.

## Sources / Prior art

- The template's release notes of v0.13.1, *CI runs the runner once* —
  <https://github.com/hivevm/nuc/releases/tag/v0.13.1>.
- GitHub, environment variables of a workflow, and how a matrix names its check runs —
  <https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax>.

## Consequences

- Positive: what CI runs is what a developer runs. `DOCKER_HOST`, `BROOD_INTEGRATION`, and
  `CHECK_ALL_JOBS` are the whole difference.
- Positive: the accepted ADRs and the names of their checks stay as they are.
- Negative / trade-offs: the checks and the build run five times for each pull request. The
  self-tests run five times only where a script, a skill, or a hook changed.
- Negative / trade-offs: a fault in a document turns each of the five red.
- Follow-ups: whether the five runs are worth their time, once their durations are known.

## Enforcement

The rule `github/check-lists` of `scripts/host/github/check-github.sh` fails where one of the four
runs another script or is missing from the required checks (clause 1). It counts no checks, so it
does not decide that the four are allowed. `scripts/test-check-all.sh` checks that the options of
`BROOD_INTEGRATION` reach the integration check (clause 2). It cites this ADR with a `Verifies:`
marker.

**Not mechanically decidable:** which options, engine, and value of `CHECK_ALL_JOBS` each of the
four sets in the workflow (clauses 2 and 3). The output of each names the engine tests it ran, and
the review reads it.
