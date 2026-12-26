# OPS-engines-gated-by-nuc: CI decides the engine tests on each engine Brood is tested on, each check by `nuc gate --ci`, and the integration check reads its options from the environment

- **Status:** 🟢 accepted
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `.devcontainer/`, `.github/workflows/`, `nuc.toml`, `scripts/check-integration.sh`, the required checks named in `CONTRIBUTING.md`, every change that reaches the container engine
- **Supersedes:** [OPS-engines-tested-by-ci](OPS-engines-tested-by-ci.md)
- **Narrows:** NUC-host-is-an-adapter §4, NUC-checks-run-by-nuc §3

## Context

Brood drives container engines, so its integration tests need one (G-1, Q-2, Q-3, Q-4). The Dev
Container must not reach the host's daemon
([NUC-container-hides-host-daemon §2](NUC-container-hides-host-daemon.md)). The decision on the
Dev Container, the engines, and the four checks stands as OPS-engines-tested-by-ci took it. Its
Context and Alternatives hold here too.

The template release v0.16.0 changed what that ADR rested on:

- The runner `scripts/check-all.sh` is gone. `nuc gate` runs the template's list and the
  `[[check]]` tables of `nuc.toml`
  ([NUC-checks-run-by-nuc §2](NUC-checks-run-by-nuc.md)).
- The template's earlier ADR on the checks is superseded by NUC-checks-run-by-nuc. Its clause 8,
  which the old ADR read for the word "narrows", has no successor.
- NUC-host-is-an-adapter §4 changed in meaning. It names `nuc gate --ci` in place of the runner.
  It refuses a gate step with an `if:`, and a job with `needs:`.
- A table's `run` takes no variable and no shell. An `env:` of the step still reaches the checks.
- nuc reads `not_gates` in `nuc.toml` for a workflow that runs no gate.

The release's notes ask a project to supersede an ADR that cites clause 8 of the earlier ADR on the
checks, or a clause changed in meaning (NUC-decisions-are-proposed-then-accepted §6). So this ADR
restates the decision whole. Clauses 1 to 11 keep their numbers, so that a citation of a clause
moves by its identifier alone. Clauses 8 to 11 name nuc in place of the runner.

Four jobs are still neither one job nor a matrix. This narrows clause 4 of the adapter and clause
3 of NUC-checks-run-by-nuc in the number of jobs alone. Each job runs the one list with the range.

## Decision

We will give the Dev Container the Rust Feature and no container engine. The engine tests decide in
CI, where the checks `build`, `integration`, `podman`, and `kiri` each run `nuc gate --ci` with
their engine.

1. **Base.** The Dev Container must keep the image `mcr.microsoft.com/devcontainers/base:debian`.
2. **Rust.** The Definition must add `ghcr.io/devcontainers/features/rust:1`, locked in
   `.devcontainer/devcontainer-lock.json`. The toolchain file selects the release.
3. **No engine.** The Definition must not add an engine, a socket, or a Feature that brings either.
4. **Integration tests.** The tests that need an engine must run in the CI check `integration` of
   `checks.yml`, on a runner with Docker.
5. **No duty before a push.** Neither an agent nor the maintainer must run the engine tests on a
   host with an engine before a push. `nuc gate` runs them wherever an engine answers.
6. **The CI check decides.** A change that reaches the engine is ready for `main` only once the CI
   check `integration` passed on its pull request. A fault the check finds is fixed on the branch.
   Nobody must run the check again without a fix until it turns green.
7. **What lowers the cost.** A fault of a kind the check found once becomes a test without an
   engine, a check, or a convention, where one can decide it. A design revision counts the rounds
   of CI the faults cost.
8. **Runs.** Each of the four must run `nuc gate --ci` with the range of the pull request.
   - Each check run of them must be a required check of `CONTRIBUTING.md`.
   - `build` takes the place of the template's `checks`.
   - `build` runs without an engine.
   - `integration` runs on the Docker of the CI machine.
   - `podman` runs on rootful and on rootless Podman.
   - `kiri` runs on Kiri.
9. **Options.** `scripts/check-integration.sh` must read the words of `BROOD_INTEGRATION` as
   options, before those of its command line.
   - Its table in `nuc.toml` must run it without an argument.
   - The gate step of `integration`, `podman`, and `kiri` must set the variable in its `env:`.
   - `integration` sets `--require-engine`.
   - `podman` and `kiri` set `--require-engine --checklist`.
   - Without the variable, the engine tests skip where no engine answers.
10. **Alone beside an engine.** `integration`, `podman`, and `kiri` must set `NUC_GATE_JOBS` to 1.
    Then `nuc gate` runs one check at a time. A local run beside an engine keeps its default.
11. **Idle test.** `.github/workflows/idle-tunnel.yml` must gate no pull request. `nuc.toml` must
    name it under `not_gates`, as it names the release workflow.

**Out of scope:**

- an engine inside the container, which a superseding ADR may add once a host proves nested Podman
  without privileges;
- Compose;
- the release workflow.

## Latitude

- [Container access](../../.agents/skills/propose-adr/concepts/container-access.md) may change to an
  engine inside by a superseding ADR.

## Alternatives considered

- **Keep OPS-engines-tested-by-ci as it reads** — no new record. Its clauses 8 to 11 name a runner
  that no longer exists. Its narrowing rests on a clause with no successor.
- **One job with a matrix `checks (<engine>)`** — it would narrow nothing. The names of the required
  checks change, and this ADR and two more name them.
- **The options as arguments in the table** — a table's `run` takes no variable, so each job would
  need a table of its own. checks/declared then fails each table that a job does not run.
- **Turn github/check-lists off for the two workflows that are no gate** — what v0.15.0 offered
  until nuc 0.13.0. It also turns off the check of the required checks.

## Sources / Prior art

- OPS-engines-tested-by-ci, its Context, Alternatives, and Sources.
- The template's release notes of v0.15.0 and v0.16.0 —
  <https://github.com/hivevm/nuc/releases/tag/v0.15.0>,
  <https://github.com/hivevm/nuc/releases/tag/v0.16.0>.
- `CONTRIBUTING.md`, on what a table of `nuc.toml` runs.

## Consequences

- Positive: each check keeps the name an accepted ADR gives it.
- Positive: what CI runs is what a developer runs. `DOCKER_HOST`, `BROOD_INTEGRATION`, and
  `NUC_GATE_JOBS` are the whole difference.
- Negative / trade-offs: the checks and the build run five times for each pull request.
  `nuc gate` runs every declared self-test on every run, so each of the five runs them all.
- Negative / trade-offs: a fault in a document turns each of the five red.
- Follow-ups: whether the five runs are worth their time, once their durations are known.

## Enforcement

The rule `devcontainer/socket` of `nuc` refuses a socket mount, and `devcontainer/lock` an unlocked
Feature. The CI check `integration` runs the integration check with `--require-engine`. A pull
request whose engine tests fail is red there. `scripts/test-check-integration.sh` checks the skip
without an engine and the refusal under `--require-engine`. It checks that the check takes the words
of `BROOD_INTEGRATION` as options. It and `crates/brood-cli/tests/exec_tunnel.rs` cite this ADR with
a `Verifies:` marker from its acceptance on.

The rule `github/check-lists` fails where one of the four runs a check beside the gate. It fails
where one is missing from the required checks (clause 8). It fails on a workflow without a gate that
`not_gates` does not name (clause 11). The rule `checks/declared` fails on a table that no gate step
stands for.

**Not mechanically decidable:** that a fault the CI check found once becomes a test, a check, or a
convention (clause 7). A design revision reads it from the rounds of CI. Neither is which options,
engine, and value of `NUC_GATE_JOBS` each of the four sets (clauses 9 and 10). The output of each
names the engine tests it ran, and the review reads it.
