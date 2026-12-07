# OPS-engine-tests-only-in-ci: The Dev Container adds Rust and no engine, and the CI check integration alone decides the engine tests

- **Status:** 🟢 accepted
- **Date:** 2026-11-30
- **Deciders:** Brood maintainers
- **Applies to:** `.devcontainer/`, `.github/workflows/checks.yml`, `scripts/check-integration.sh`, every change that reaches the container engine

## Context

Brood drives container engines, so its integration tests need one (G-1, Q-2, Q-3, Q-4). The Dev
Container of the repository must not reach the host's daemon
([NUC-container-hides-host-daemon §2](NUC-container-hides-host-daemon.md)). The catalogue entry
[container access](../../.agents/skills/propose-adr/concepts/container-access.md) offers three
options:

- *No container access*: unit tests in the container, integration tests in CI only.
- *Compose with service containers*: fixed services beside the workspace. Brood's tests start
  and inspect containers themselves, so fixed services do not fit.
- *An engine inside*: the Docker-in-Docker Feature runs the container privileged, and nested
  Podman is untried on the maintainer's host.

The base image ships no Rust. The official Rust Feature installs rustup, and the toolchain file
then selects the pinned release
([OPS-rust-workspace-with-cargo §1](OPS-rust-workspace-with-cargo.md)).

The tests that need an engine are marked `#[ignore]`
([OPS-rust-workspace-with-cargo §5](OPS-rust-workspace-with-cargo.md)) and run through
`scripts/check-integration.sh`, which `scripts/check-all.sh` calls. Where `docker info` answers,
they run. Where it does not, the check says it skipped. The CI check `integration` passes
`--require-engine`, so there they must run. The CI checks `podman` and `kiri` run Q-4's checklist
against the other engines
([ARC-host-ids-gated-per-engine §8](ARC-host-ids-gated-per-engine.md)). The agents work in the Dev
Container, so a fault that only an engine shows reaches CI first. A design revision counted the
rounds of CI such faults cost: a container name taken by a command's own argument, a test that ran
in the user's home, and a test that compared a line the terminal ended with CR LF.

## Decision

We will give the Dev Container the Rust Feature and no container engine, and leave the engine
tests to the CI check `integration`.

1. **Base.** The Dev Container must keep the image `mcr.microsoft.com/devcontainers/base:debian`.
2. **Rust.** The Definition must add `ghcr.io/devcontainers/features/rust:1`, locked in
   `.devcontainer/devcontainer-lock.json`. The toolchain file selects the release.
3. **No engine.** The Definition must not add an engine, a socket, or a Feature that brings
   either.
4. **Integration tests.** The tests that need an engine must run in the CI check `integration` of
   `checks.yml`, on a runner with Docker.
5. **No duty before a push.** Neither an agent nor the maintainer must run the engine tests on a
   host with an engine before a push. `scripts/check-all.sh` runs them wherever an engine answers.
6. **The CI check decides.** A change that reaches the engine is ready for `main` only once the CI
   check `integration` passed on its pull request. A fault the check finds is fixed on the
   branch. Nobody must run the check again without a fix until it turns green.
7. **What lowers the cost.** A fault of a kind the check found once becomes a test without an
   engine, a check, or a convention, where one can decide it. A design revision counts the rounds
   of CI the faults cost.

**Out of scope:**

- an engine inside the container, which a superseding ADR may add once a host proves nested
  Podman without privileges;
- Compose.

## Latitude

- [Container access](../../.agents/skills/propose-adr/concepts/container-access.md) may change
  to an engine inside by a superseding ADR.

## Alternatives considered

- **Docker-in-Docker** — runs the container privileged, and with it every agent session.
- **Nested Podman** — untried on the maintainer's host. The catalogue asks to try it before an
  ADR claims it. It weighs against Q-1 as well.
- **Compose with service containers** — Brood's tests start containers themselves.
- **A duty to run `scripts/check-all.sh` on a host with an engine before a push** — each change
  to the engine would wait for the maintainer's host, though the CI check runs the same tests on
  every pull request.

## Sources / Prior art

- Dev Containers, *Rust Feature* — <https://github.com/devcontainers/features/tree/main/src/rust>.
- Dev Containers, *Docker-in-Docker Feature* —
  <https://github.com/devcontainers/features/tree/main/src/docker-in-docker>.
- The catalogue entry
  [container access](../../.agents/skills/propose-adr/concepts/container-access.md).
- The hand-offs of the design revisions, which counted the rounds of CI.

## Consequences

- Positive: the Dev Container stays unprivileged, and no agent session reaches an engine.
- Positive: an agent in the Dev Container works without a host engine, and no push waits on one.
- Negative / trade-offs: an agent cannot run the integration tests locally. A change to the Exec
  Tunnel is proven only by CI, or by the maintainer on the host.
- Negative / trade-offs: a fault that only an engine shows costs a round of CI, some minutes of
  the CI check `integration` and a commit of the fix.
- Follow-ups: whether nested Podman works without privileges on the maintainer's host; tests
  without an engine for the kinds of fault the CI check keeps finding.

## Enforcement

`scripts/check-devcontainer.sh` refuses a socket mount and an unlocked Feature. Its self-test cites
[NUC-container-hides-host-daemon](NUC-container-hides-host-daemon.md). The CI check `integration`
of `checks.yml` runs `scripts/check-integration.sh --require-engine`, and a pull request whose
engine tests fail is red. `scripts/test-check-integration.sh` checks the skip without an engine and
the refusal under `--require-engine`. It and the integration test
`crates/brood-cli/tests/exec_tunnel.rs`, which runs only where clause 4 puts it, cite this ADR
with a `Verifies:` marker.

**Not mechanically decidable:** that a fault the CI check found once becomes a test, a check, or
a convention. A design revision reads it from the rounds of CI.
