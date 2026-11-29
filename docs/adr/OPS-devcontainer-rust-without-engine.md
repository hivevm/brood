# OPS-devcontainer-rust-without-engine: The Dev Container adds Rust and no engine; tests that need one run in CI

- **Status:** 🟢 accepted
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** `.devcontainer/`, `.github/workflows/checks.yml`

## Context

Brood drives container engines, so its integration tests need one (G-1, Q-2, Q-3). The Dev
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
([OPS-rust-workspace-with-cargo](OPS-rust-workspace-with-cargo.md)).

## Decision

We will add the Rust Feature to the Dev Container and give it no container engine, so tests that
need one run only in CI.

1. **Base.** The Dev Container must keep the image `mcr.microsoft.com/devcontainers/base:debian`.
2. **Rust.** The definition must add `ghcr.io/devcontainers/features/rust:1`, locked in
   `.devcontainer/devcontainer-lock.json`. The toolchain file selects the release.
3. **No engine.** The definition must not add an engine, a socket, or a Feature that brings
   either.
4. **Integration tests.** The tests that need an engine must run in the job `integration` of
   `checks.yml`, on a runner with Docker.

**Out of scope:** an engine inside the container, which a superseding ADR may add once a host
proves nested Podman without privileges; Compose.

## Latitude

- [Container access](../../.agents/skills/propose-adr/concepts/container-access.md) may change
  to an engine inside by a superseding ADR.

## Alternatives considered

- **Docker-in-Docker** — runs the container privileged, and with it every agent session.
- **Nested Podman** — untried on the maintainer's host. The catalogue asks to try it before an
  ADR claims it.
- **Compose with service containers** — Brood's tests start containers themselves.

## Sources / Prior art

- Dev Containers, *Rust Feature* — <https://github.com/devcontainers/features/tree/main/src/rust>.
- Dev Containers, *Docker-in-Docker Feature* —
  <https://github.com/devcontainers/features/tree/main/src/docker-in-docker>.
- The catalogue entry
  [container access](../../.agents/skills/propose-adr/concepts/container-access.md).

## Consequences

- Positive: the Dev Container stays unprivileged, and no agent session reaches an engine.
- Negative / trade-offs: an agent cannot run the integration tests locally. A change to the Exec
  Tunnel is proven only by CI, or by the maintainer on the host.
- Follow-ups: whether nested Podman works without privileges on the maintainer's host.

## Enforcement

`scripts/check-devcontainer.sh` refuses a socket mount and an unlocked Feature. Its self-test cites
[NUC-container-hides-host-daemon](NUC-container-hides-host-daemon.md). The integration test of the
first ticket cites this ADR with a `Verifies:` marker, since it runs only where clause 4 puts it.
