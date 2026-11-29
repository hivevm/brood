# ARC-backends-behind-one-trait: Container platforms sit behind one Backend trait, the Docker API through bollard first

- **Status:** ⚪ superseded by [ARC-backends-start-containers](ARC-backends-start-containers.md)
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`

## Context

Brood lists containers, uploads the Brood Server, and opens an Exec Tunnel (G-1, G-5). Docker,
Podman, and Kiri offer a Docker-compatible API (*Constraints*). Kubernetes is a non-goal for now,
but the vision keeps it open, and a pod's exec offers the same attached streams.

`bollard` is the maintained asynchronous client of the Docker Engine API in Rust, release 0.21.1 on
crates.io on 2026-11-28. It speaks to a Unix socket, a named pipe, or TCP, so it reaches Podman's
compatible socket too. `kube` is the Kubernetes client of the Rust ecosystem, and it offers exec
with attached streams.

## Decision

We will put every container platform behind one `Backend` trait in `brood-core`, and implement the
Docker API through `bollard` first.

1. **Trait.** `brood-core` must define a `Backend` trait with the operations Brood needs: list
   containers, inspect one, upload files into it, and exec in it with attached standard streams.
2. **Callers.** Code outside a Backend's own module must call a container platform only through
   the trait.
3. **Docker.** The first Backend must speak the Docker Engine API through `bollard`, to the socket
   that `DOCKER_HOST` or the platform's default names.
4. **Kubernetes.** A Kubernetes Backend, when it comes, must implement the same trait through
   `kube`.

**Out of scope:** starting a Workspace, which the `devcontainer` CLI does
([API-devcontainer-cli-starts-workspaces](API-devcontainer-cli-starts-workspaces.md)); choosing a
Backend per Workspace.

## Latitude

None.

## Alternatives considered

- **Shelling out to the `docker` CLI** — needs the CLI on the host, parses text, and loses the
  streams' types.
- **No trait until Kubernetes comes** — simpler today. Every caller would bind to `bollard`, and
  tests would need a real engine for what a fake Backend decides.
- **`docker-api` or `shiplift`** — less maintained than `bollard`.

## Sources / Prior art

- bollard — <https://github.com/fussybeaver/bollard>, release 0.21.1 on crates.io, read on
  2026-11-28.
- Podman, *Docker-compatible REST API* — <https://docs.podman.io/en/latest/_static/api.html>.
- kube — <https://github.com/kube-rs/kube>, `Api::exec` with attached streams.

## Consequences

- Positive: a fake Backend tests placement and the tunnel's plumbing without an engine, and
  Podman and Kiri need no code of their own.
- Negative / trade-offs: the trait has to fit Kubernetes before Kubernetes code exists to check
  it.
- Follow-ups: where a Backend is chosen when a host has several engines.

## Enforcement

A unit test of `brood-core` places the Brood Server through a fake `Backend` and cites this ADR
with a `Verifies:` marker. Clause 2 is review.
