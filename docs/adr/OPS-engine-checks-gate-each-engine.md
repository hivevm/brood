# OPS-engine-checks-gate-each-engine: The engine tests decide in CI, one required check per engine of Q-4

- **Status:** 🟢 accepted
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `.devcontainer/`, `.github/workflows/`, `nuc.toml`, `scripts/check-integration.sh`, the required checks named in `CONTRIBUTING.md`, every change that reaches the container engine
- **Narrows:** NUC-host-is-an-adapter §4, NUC-checks-run-by-nuc §3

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
([OPS-rust-workspace-checked-by-nuc §1](OPS-rust-workspace-checked-by-nuc.md)).

The tests that need an engine are marked `#[ignore]`
([OPS-rust-workspace-checked-by-nuc §5](OPS-rust-workspace-checked-by-nuc.md)) and run through
`scripts/check-integration.sh`, a `[[check]]` table of `nuc.toml`. Where `docker info` answers,
they run. Where it does not, the check says it skipped. The agents work in the Dev Container, so a
fault that only an engine shows reaches CI first. A design revision counted the rounds of CI such
faults cost: a container name taken by a command's own argument, a test that ran in the user's
home, and a test that compared a line the terminal ended with CR LF.

Q-4 names Docker, rootful and rootless Podman, and Kiri, measured by the CI matrix. Its checklist
measures, among others, the host user's IDs that the remote user gets
([ARC-host-ids-for-remote-user](ARC-host-ids-for-remote-user.md)). A GitHub runner has Podman
installed. The required checks of `CONTRIBUTING.md` are the jobs of the workflow `checks.yml`
([NUC-checks-run-by-nuc §3](NUC-checks-run-by-nuc.md)). The rule `github/check-lists` of `nuc`
holds that list against those jobs, and a job of another workflow cannot be named there.

`nuc gate` runs the template's list and the `[[check]]` tables of `nuc.toml`
([NUC-checks-run-by-nuc §2](NUC-checks-run-by-nuc.md)). NUC-host-is-an-adapter §4 has each job of CI
run `nuc gate --ci`. It refuses a gate step with an `if:`, and a job with `needs:`. A table's `run`
takes no variable and no shell. An `env:` of the step still reaches the checks. nuc reads
`not_gates` in `nuc.toml` for a workflow that runs no gate.

Forces on the CI:

- **The names are decided.** A matrix of one job reports `checks (<entry>)`, so the required checks
  would change their names.
- **The engines differ in their setup.** Podman serves its API from a command, and Kiri is installed
  from a package. A matrix would put each step behind a condition.
- **The gate knows no options for one check.** What a job sets has to reach the integration check
  through the environment.
- **A slow check beside others.** The engine tests start containers and wait for them.
- **Narrowing or contradiction.** Four jobs are neither one job nor a matrix, and a project that
  contradicts a base clause forks the template ([NUC-base-is-fixed §1](NUC-base-is-fixed.md)). This
  decision departs from the number of jobs alone, and so narrows clause 4 of the adapter and clause
  3 of NUC-checks-run-by-nuc. Each job runs the one list with the range, sets its toolchain up as
  steps, and is a required check. The base rejects jobs by group because their lists need to be
  kept in agreement. Here each job runs the one list. The base accepts the cost of a run per entry
  with its matrix.

## Decision

We will give the Dev Container the Rust Feature and no container engine, and gate a merge on each
engine of Q-4: the engine tests decide in CI, where the checks `build`, `integration`, `podman`,
and `kiri` each run `nuc gate --ci` with their engine.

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
9. **Q-4's checklist.** The workflow `checks.yml` runs Q-4's checklist on each engine Q-4 names, in
   these jobs:
   - `integration` on Docker;
   - `podman` on rootful and on rootless Podman, one entry of its matrix each;
   - `kiri` on Kiri.

   Each check run of these jobs must be a required check of `CONTRIBUTING.md`. The checklist
   starts a Workspace with a Feature and finds the derived image's entrypoint, command, and
   environment kept. It finds a file the remote user writes into the folder owned by the host user.
10. **Options.** `scripts/check-integration.sh` must read the words of `BROOD_INTEGRATION` as
    options, before those of its command line.
    - Its table in `nuc.toml` must run it without an argument.
    - The gate step of `integration`, `podman`, and `kiri` must set the variable in its `env:`.
    - `integration` sets `--require-engine`.
    - `podman` and `kiri` set `--require-engine --checklist`.
    - Without the variable, the engine tests skip where no engine answers.
11. **Alone beside an engine.** `integration`, `podman`, and `kiri` must set `NUC_GATE_JOBS` to 1.
    Then `nuc gate` runs one check at a time. A local run beside an engine keeps its default.
12. **Idle test.** `.github/workflows/idle-tunnel.yml` must gate no pull request. `nuc.toml` must
    name it under `not_gates`, as it names the release workflow.

**Out of scope:**

- an engine inside the container, which a superseding ADR may add once a host proves nested Podman
  without privileges;
- Compose;
- the release workflow;
- the settings of the ruleset on `main`, which a maintainer sets by `CONTRIBUTING.md`.

## Latitude

- [Container access](../../.agents/skills/propose-adr/concepts/container-access.md) may change to an
  engine inside by a superseding ADR.

## Alternatives considered

- **Docker-in-Docker** — runs the container privileged, and with it every agent session.
- **Nested Podman** — untried on the maintainer's host. The catalogue asks to try it before an ADR
  claims it. It weighs against Q-1 as well.
- **Compose with service containers** — Brood's tests start containers themselves.
- **A duty to run the engine tests on a host with an engine before a push** — each change to the
  engine would wait for the maintainer's host, though the CI check runs the same tests on every
  pull request.
- **One job with a matrix `checks (<engine>)`** — it would narrow nothing. The names of the required
  checks change, and this ADR and two more name them.
- **`checks` beside the four** — it keeps the template's name. `build` and `checks` would run the
  same.
- **Only the integration check beside an engine** — the shortest runs. The template's rule refuses
  it, since a job of CI runs the gate and no script beside it.
- **The engines in a workflow that is no gate** — such a workflow may run one script alone. Clause
  9 requires these checks.
- **The four run by `scripts/check-all.sh`, which handed the words of `BROOD_INTEGRATION` over as
  arguments** — an earlier decision, with every other clause as here, and `CHECK_ALL_JOBS` in
  place of `NUC_GATE_JOBS`. It did not stand: since the template release v0.14.0, `nuc gate` read
  the `run` lines of that runner and refused every commit where one held a variable.
- **The four run by `scripts/check-all.sh`, which called the integration check without an argument
  and left the variable in its environment** — an earlier decision, with every other clause as
  here: the runner named the idle test as no gate, and the narrowing rested on clause 8 of the
  template's earlier ADR on the checks. It did not stand: the template release v0.16.0 removed the
  runner, `nuc gate` runs the tables of `nuc.toml` in its place, and that clause has no successor.
- **The options as arguments in the table** — a table's `run` takes no variable, so each job would
  need a table of its own. `checks/declared` then fails each table that a job does not run.
- **Turn `github/check-lists` off for the two workflows that are no gate** — what v0.15.0 offered
  until nuc 0.13.0. It also turns off the check of the required checks.
- **A checklist on the maintainer's host in place of a CI job** — a measure no pull request
  repeats.
- **Podman measured by a workflow of its own, not a required check** — an earlier decision ran Q-4's
  checklist on rootful and rootless Podman in the workflow `podman.yml`, and Kiri ran in
  `kiri.yml`. It did not stand: neither was a required check, so a pull request that broke Brood
  on Podman or Kiri still merged. On 2026-12-07 the maintainer decided that the measure of every
  engine Q-4 names blocks a merge.
- **Keep `podman.yml` and `kiri.yml`, and call them from jobs of `checks.yml`** — a called
  workflow's check runs report as `<job> / <called job>`. The rule `github/check-lists` of `nuc`
  reads neither that name nor a job that only calls a workflow, since each job runs the gate.
  Neither does `.github/scripts/sensor-repo-settings.sh`, which reads job names and the check runs
  of a matrix. Both come from the template.

## Sources / Prior art

- Dev Containers, *Rust Feature* — <https://github.com/devcontainers/features/tree/main/src/rust>.
- Dev Containers, *Docker-in-Docker Feature* —
  <https://github.com/devcontainers/features/tree/main/src/docker-in-docker>.
- The catalogue entry [container
  access](../../.agents/skills/propose-adr/concepts/container-access.md).
- The hand-offs of the design revisions, which counted the rounds of CI.
- The template's release notes of v0.13.1, *CI runs the runner once*, and of v0.15.0 and v0.16.0 —
  <https://github.com/hivevm/nuc/releases/tag/v0.13.1>,
  <https://github.com/hivevm/nuc/releases/tag/v0.15.0>,
  <https://github.com/hivevm/nuc/releases/tag/v0.16.0>.
- `CONTRIBUTING.md`, on what a table of `nuc.toml` runs.
- GitHub, environment variables of a workflow, and how a matrix names its check runs —
  <https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax>.
- GitHub's names of required checks, a reusable workflow's as `<job name> / <reusable job name>`:
  <https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/troubleshooting-rules>.

## Consequences

- Positive: the Dev Container stays unprivileged, and no agent session reaches an engine.
- Positive: an agent in the Dev Container works without a host engine, and no push waits on one.
- Positive: each check keeps the name an accepted ADR gives it.
- Positive: what CI runs is what a developer runs. `DOCKER_HOST`, `BROOD_INTEGRATION`, and
  `NUC_GATE_JOBS` are the whole difference.
- Positive: a pull request that breaks Q-4's checklist on any engine Q-4 names does not merge.
- Negative / trade-offs: an agent cannot run the integration tests locally. A change to the Exec
  Tunnel is proven only by CI, or by the maintainer on the host.
- Negative / trade-offs: a fault that only an engine shows costs a round of CI, some minutes of the
  CI check `integration` and a commit of the fix.
- Negative / trade-offs: the checks and the build run five times for each pull request.
  `nuc gate` runs every declared self-test on every run, so each of the five runs them all.
- Negative / trade-offs: a fault in a document turns each of the five red.
- Negative / trade-offs: the jobs `podman` and `kiri` take three runners for up to 30 minutes
  each. They run wherever `checks.yml` runs: on each pull request, on each push to `main`, on
  the weekly schedule, and when started by hand.
- Negative / trade-offs: a fault of Kiri's own, a young engine, blocks every merge until it is
  worked around or Kiri's pin moves.
- Follow-ups: whether nested Podman works without privileges on the maintainer's host; tests without
  an engine for the kinds of fault the CI check keeps finding.
- Follow-ups: whether the five runs are worth their time, once their durations are known.
- Follow-ups: a check of the template that reads the check runs of a called workflow.

## Enforcement

The rule `devcontainer/socket` of `nuc` refuses a socket mount, and `devcontainer/lock` an unlocked
Feature. The CI check `integration` runs the integration check with `--require-engine`. A pull
request whose engine tests fail is red there. `scripts/test-check-integration.sh` checks the skip
without an engine and the refusal under `--require-engine`. It checks that the check takes the words
of `BROOD_INTEGRATION` as options. It and `crates/brood-cli/tests/exec_tunnel.rs` cite this ADR with
a `Verifies:` marker.

The integration test of Q-4's checklist, `crates/brood-cli/tests/workspaces.rs`, runs in the jobs
`integration`, `podman`, and `kiri` of `checks.yml` (clause 9) and cites this ADR with a
`Verifies:` marker.

The rule `github/check-lists` fails where one of the four runs a check beside the gate. It fails
where one is missing from the required checks (clauses 8 and 9). It fails on a workflow without a
gate that `not_gates` does not name (clause 12). The rule `checks/declared` fails on a table that no
gate step stands for.

**Not mechanically decidable:** that a fault the CI check found once becomes a test, a check, or a
convention (clause 7). A design revision reads it from the rounds of CI. Neither is which options,
engine, and value of `NUC_GATE_JOBS` each of the four sets (clauses 10 and 11). The output of each
names the engine tests it ran, and the review reads it. Nor is which entries of the matrix of
`podman` the required checks name. The rule reads the name before a matrix's values alone, so a
review checks that both entries stay listed.
