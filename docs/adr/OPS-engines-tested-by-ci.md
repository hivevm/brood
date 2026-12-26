# OPS-engines-tested-by-ci: CI decides the engine tests on each engine Brood is tested on, and the integration check reads its options from the environment

- **Status:** ⚪ superseded by [OPS-engines-gated-by-nuc](OPS-engines-gated-by-nuc.md)
- **Date:** 2026-12-20
- **Deciders:** Brood maintainers
- **Applies to:** `.devcontainer/`, `.github/workflows/`, `scripts/check-all.sh`, `scripts/check-integration.sh`, the required checks named in `CONTRIBUTING.md`, every change that reaches the container engine
- **Supersedes:** [OPS-engine-tests-decided-in-ci](OPS-engine-tests-decided-in-ci.md)
- **Narrows:** NUC-host-is-an-adapter §4, NUC-checks-are-bash §5

## Context

Brood drives container engines, so its integration tests need one (G-1, Q-2, Q-3, Q-4). The Dev
Container of the repository must not reach the host's daemon
([NUC-container-hides-host-daemon §2](NUC-container-hides-host-daemon.md)). The catalogue entry
[container access](../../.agents/skills/propose-adr/concepts/container-access.md) offers three
options:

- *No container access*: unit tests in the container, integration tests in CI only.
- *Compose with service containers*: fixed services beside the workspace. Brood's tests start and
  inspect containers themselves, so fixed services do not fit.
- *An engine inside*: the Docker-in-Docker Feature runs the container privileged, and nested Podman
  is untried on the maintainer's host.

The base image ships no Rust. The official Rust Feature installs rustup, and the toolchain file then
selects the pinned release
([OPS-rust-workspace-without-protoc §1](OPS-rust-workspace-without-protoc.md)).

The tests that need an engine are marked `#[ignore]`
([OPS-rust-workspace-without-protoc §5](OPS-rust-workspace-without-protoc.md)) and run through
`scripts/check-integration.sh`, which `scripts/check-all.sh` calls. Where `docker info` answers,
they run. Where it does not, the check says it skipped. The CI check `integration` passes
`--require-engine`, so there they must run. The CI checks `podman` and `kiri` run Q-4's checklist
against the other engines ([ARC-host-ids-gated-per-engine §8](ARC-host-ids-gated-per-engine.md)).
The agents work in the Dev Container, so a fault that only an engine shows reaches CI first. A
design revision counted the rounds of CI such faults cost: a container name taken by a command's own
argument, a test that ran in the user's home, and a test that compared a line the terminal ended
with CR LF.

Four checks of `checks.yml` are required by accepted ADRs, under these names:

- `build` ([OPS-rust-workspace-without-protoc §4](OPS-rust-workspace-without-protoc.md));
- `integration`, on Docker (clause 4);
- `podman`, with an entry each for rootful and rootless, and `kiri`
  ([ARC-host-ids-gated-per-engine §8](ARC-host-ids-gated-per-engine.md)).

The template runs its checks in one CI job that calls `scripts/check-all.sh`
([NUC-host-is-an-adapter §4](NUC-host-is-an-adapter.md)), and the required checks name that job
([NUC-checks-are-bash §5](NUC-checks-are-bash.md)). Its check refuses each workflow whose job runs
another script. A project may make that one job a matrix.

Forces on the CI:

- **The names are decided.** A matrix reports `checks (<entry>)`, so it would need a superseding ADR
  for each ADR that names them.
- **The engines differ in their setup.** Podman serves its API from a command, and Kiri is installed
  from a package. A matrix would put each step behind a condition.
- **The runner knows no options for one check.** What a job sets has to reach the integration check
  through the environment.
- **The gate reads the list.** Since the template's release v0.14.0, `nuc gate` reads the `run`
  lines of `scripts/check-all.sh`. It refuses every commit where one holds a variable. The
  superseded ADR had the runner hand the words of the variable over as arguments, which such a line
  did. This ADR changes that one clause, clause 9, and keeps every other as it was.
- **A slow check beside others.** The engine tests start containers and wait for them.
- **Narrowing or contradiction.** Four jobs are neither one job nor a matrix, and a project that
  contradicts a base clause forks the template ([NUC-base-is-fixed §1](NUC-base-is-fixed.md)). This
  decision departs from the number of jobs alone. Each job calls the runner with the range, sets its
  toolchain up as steps, and is a required check. The base rejects jobs by group because their lists
  need to be kept in agreement. Here each job runs the one list. The base accepts the cost of a run
  per entry with its matrix.
  - For a narrowing: [NUC-checks-are-bash §8](NUC-checks-are-bash.md) says "narrows" of a project
    that replaces the template's scripts by a binary. The base thus uses the word for a departure.
  - Against it: the template's catalogue entry *Toolchain* says "The project adds no job".

## Decision

We will give the Dev Container the Rust Feature and no container engine. The engine tests decide in
CI, where the checks `build`, `integration`, `podman`, and `kiri` run `scripts/check-all.sh`, each
with its engine.

1. **Base.** The Dev Container must keep the image `mcr.microsoft.com/devcontainers/base:debian`.
2. **Rust.** The Definition must add `ghcr.io/devcontainers/features/rust:1`, locked in
   `.devcontainer/devcontainer-lock.json`. The toolchain file selects the release.
3. **No engine.** The Definition must not add an engine, a socket, or a Feature that brings either.
4. **Integration tests.** The tests that need an engine must run in the CI check `integration` of
   `checks.yml`, on a runner with Docker.
5. **No duty before a push.** Neither an agent nor the maintainer must run the engine tests on a
   host with an engine before a push. `scripts/check-all.sh` runs them wherever an engine answers.
6. **The CI check decides.** A change that reaches the engine is ready for `main` only once the CI
   check `integration` passed on its pull request. A fault the check finds is fixed on the branch.
   Nobody must run the check again without a fix until it turns green.
7. **What lowers the cost.** A fault of a kind the check found once becomes a test without an
   engine, a check, or a convention, where one can decide it. A design revision counts the rounds of
   CI the faults cost.
8. **Runs.** Each of the four must call the runner with the range of the pull request. Each check
   run of them must be a required check of `CONTRIBUTING.md`. `build` takes the place of the
   template's `checks`.
   - `build` runs without an engine.
   - `integration` runs on the Docker of the CI machine.
   - `podman` runs on rootful and on rootless Podman.
   - `kiri` runs on Kiri.
9. **Options.** `scripts/check-integration.sh` must read the words of `BROOD_INTEGRATION` as
   options, before those of its command line. The runner must call it without an argument and leave
   the variable in its environment. `integration` sets `--require-engine`. `podman` and `kiri` set
   `--require-engine --checklist`. Without the variable, the engine tests skip where no engine
   answers.
10. **Alone beside an engine.** `integration`, `podman`, and `kiri` must set `CHECK_ALL_JOBS` to 1,
    so that the runner runs one check at a time. A local run beside an engine keeps its default.
11. **Idle test.** `.github/workflows/idle-tunnel.yml` must gate no pull request. The runner must
    name it as no gate, as it names the release workflow.

**Out of scope:**

- an engine inside the container, which a superseding ADR may add once a host proves nested Podman
  without privileges;
- Compose;
- the release workflow.

## Latitude

- [Container access](../../.agents/skills/propose-adr/concepts/container-access.md) may change to an
  engine inside by a superseding ADR.

## Alternatives considered

- **Docker-in-Docker** — runs the container privileged, and with it every agent session.
- **Nested Podman** — untried on the maintainer's host. The catalogue asks to try it before an ADR
  claims it. It weighs against Q-1 as well.
- **Compose with service containers** — Brood's tests start containers themselves.
- **A duty to run `scripts/check-all.sh` on a host with an engine before a push** — each change to
  the engine would wait for the maintainer's host, though the CI check runs the same tests on every
  pull request.
- **One job with a matrix `checks (<engine>)`** — it needs no narrowing. The names of the required
  checks change, and this ADR and two more name them.
- **`checks` beside the four** — it keeps the template's name. `build` and `checks` would run the
  same.
- **Only the integration check beside an engine, as before** — the shortest runs. The template's
  check refuses it, since CI calls the runner and no script beside it.
- **The engines in a workflow that is no gate** — the runner then may run one script alone.
  [ARC-host-ids-gated-per-engine §8](ARC-host-ids-gated-per-engine.md) requires these checks.
- **The runner hands the words over as arguments**, as the superseded ADR had it — the line then
  holds a variable, and `nuc gate` refuses every commit.

## Sources / Prior art

- Dev Containers, *Rust Feature* — <https://github.com/devcontainers/features/tree/main/src/rust>.
- Dev Containers, *Docker-in-Docker Feature* —
  <https://github.com/devcontainers/features/tree/main/src/docker-in-docker>.
- The catalogue entry [container
  access](../../.agents/skills/propose-adr/concepts/container-access.md).
- The hand-offs of the design revisions, which counted the rounds of CI.
- The template's release notes of v0.13.1, *CI runs the runner once* —
  <https://github.com/hivevm/nuc/releases/tag/v0.13.1>.
- `CONTRIBUTING.md`, on what `nuc gate` reads of `scripts/check-all.sh`.
- GitHub, environment variables of a workflow, and how a matrix names its check runs —
  <https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax>.

## Consequences

- Positive: the Dev Container stays unprivileged, and no agent session reaches an engine.
- Positive: an agent in the Dev Container works without a host engine, and no push waits on one.
- Positive: what CI runs is what a developer runs. `DOCKER_HOST`, `BROOD_INTEGRATION`, and
  `CHECK_ALL_JOBS` are the whole difference.
- Positive: each check keeps the name an accepted ADR gives it.
- Negative / trade-offs: an agent cannot run the integration tests locally. A change to the Exec
  Tunnel is proven only by CI, or by the maintainer on the host.
- Negative / trade-offs: a fault that only an engine shows costs a round of CI, some minutes of the
  CI check `integration` and a commit of the fix.
- Negative / trade-offs: the checks and the build run five times for each pull request. The
  self-tests run five times only where a script, a skill, or a hook changed.
- Negative / trade-offs: a fault in a document turns each of the five red.
- Follow-ups: whether nested Podman works without privileges on the maintainer's host; tests without
  an engine for the kinds of fault the CI check keeps finding.
- Follow-ups: whether the five runs are worth their time, once their durations are known.

## Enforcement

`scripts/check-devcontainer.sh` refuses a socket mount and an unlocked Feature. Its self-test cites
[NUC-container-hides-host-daemon](NUC-container-hides-host-daemon.md). The CI check `integration` of
`checks.yml` runs `scripts/check-integration.sh --require-engine`, and a pull request whose engine
tests fail is red. `scripts/test-check-integration.sh` checks the skip without an engine and the
refusal under `--require-engine`. It and the integration test
`crates/brood-cli/tests/exec_tunnel.rs`, which runs only where clause 4 puts it, cite this ADR with
a `Verifies:` marker.

The rule `github/check-lists` of `scripts/host/github/check-github.sh` fails where one of the four
runs another script or is missing from the required checks (clause 8). It counts no checks, so it
does not decide that the four are allowed. `scripts/test-check-all.sh` checks that the
integration check finds `BROOD_INTEGRATION` in its environment and gets no argument (clause 9).
`scripts/test-check-integration.sh` checks that it takes the words as options and refuses one it
does not read. Both cite this ADR with a `Verifies:` marker.

**Not mechanically decidable:** that a fault the CI check found once becomes a test, a check, or a
convention (clause 7). A design revision reads it from the rounds of CI. Neither is which options,
engine, and value of `CHECK_ALL_JOBS` each of the four sets in the workflow (clauses 9 and 10). The
output of each names the engine tests it ran, and the review reads it.
