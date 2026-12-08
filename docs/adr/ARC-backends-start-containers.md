# ARC-backends-start-containers: Container platforms sit behind one Backend trait that also pulls, creates, and starts containers

- **Status:** ⚪ superseded by ARC-backends-open-to-new-operations
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`

## Context

Brood lists Workspaces, places the Brood Server, and opens an Exec Tunnel (G-1, G-5). It starts a
Workspace itself from the Definition
([API-devcontainer-json-subset-with-features §1](API-devcontainer-json-subset-with-features.md)),
so `brood-core` pulls an image, creates the container, and starts it. The Brood Server needs the
Definition's `remoteEnv`, so an exec carries an environment.

Docker, Podman, and Kiri offer a Docker-compatible API (*Constraints*, Q-4). `bollard` is the
maintained asynchronous client of the Docker Engine API in Rust. It speaks to a Unix socket, a
named pipe, or TCP, so it reaches Podman's and Kiri's compatible sockets too. Kubernetes is a
non-goal for now, but the vision keeps it open. `kube` is the Kubernetes client of the Rust
ecosystem, and a pod's exec offers the same attached standard streams.

The trait carries more operations than clause 1 lists. Other decisions add the ones they need:

- a build ([ARC-images-built-from-dockerfile §5](ARC-images-built-from-dockerfile.md));
- a commit and an image's inspection
  ([ARC-features-fetched-and-committed §5](ARC-features-fetched-and-committed.md),
  [ARC-features-fetched-and-committed §7](ARC-features-fetched-and-committed.md));
- whether the engine runs rootless and maps by `keep-id`
  ([ARC-host-ids-gated-per-engine §1](ARC-host-ids-gated-per-engine.md),
  [ARC-host-ids-gated-per-engine §2](ARC-host-ids-gated-per-engine.md));
- whether the engine enforces SELinux
  ([SEC-selinux-off-for-host-binds §1](SEC-selinux-off-for-host-binds.md));
- the engine's capacity
  ([API-run-args-and-host-requirements](API-run-args-and-host-requirements.md));
- a container's usage ([API-workspace-usage §1](API-workspace-usage.md));
- a container's logs as it writes them
  ([OPS-serve-exports-telemetry-over-otlp §5](OPS-serve-exports-telemetry-over-otlp.md));
- removing a container (G-14), and volumes, waits, and the stat of a file for the helper
  containers.

## Decision

We will put every container platform behind one `Backend` trait in `brood-core`, which also
pulls, creates, and starts containers, and implement the Docker API through `bollard` first.

1. **Trait.** `brood-core` must define a `Backend` trait with the operations Brood needs:
   - list containers by a label;
   - pull an image the engine does not hold;
   - create a container from an image with labels, an environment, a user, a working directory,
     an entrypoint, and mounts;
   - start a container;
   - inspect a container;
   - upload files into a container;
   - exec in a container with attached standard streams, a user, and an environment.
2. **Callers.** Code outside a Backend's own module must call a container platform only through
   the trait.
3. **Docker.** The first Backend must speak the Docker Engine API through `bollard`, to the socket
   that `DOCKER_HOST` or the platform's default names.
4. **Kubernetes.** A Kubernetes Backend, when it comes, must implement the same trait through
   `kube`.

**Out of scope:**

- stopping and removing a container;
- choosing a Backend per Workspace.

## Latitude

None.

## Alternatives considered

- **One operation that starts a Workspace from the Definition** — fewer calls in the trait, but
  each Backend would repeat the mapping from the Definition. A fake Backend could no longer show
  which container Brood asked for.
- **A trait without the start of a Workspace** — an earlier decision limited the trait to list,
  inspect, upload, and exec, since the `devcontainer` CLI was to start each Workspace. It did not
  stand once Brood read the Definition and started the container itself.
- **Shelling out to the `docker` CLI** — needs the CLI on the host, parses text, and loses the
  streams' types.
- **No trait until Kubernetes comes** — every caller would bind to `bollard`, and tests would
  need a real engine for what a fake Backend decides.
- **`docker-api` or `shiplift`** — less maintained than `bollard`.

## Sources / Prior art

- bollard — <https://github.com/fussybeaver/bollard>, release 0.21.1, `create_image`,
  `create_container`, `start_container`.
- Docker Engine API, *Create an image* and *Create a container* —
  <https://docs.docker.com/reference/api/engine/>.
- Podman, *Docker-compatible REST API* — <https://docs.podman.io/en/latest/_static/api.html>.
- kube — <https://github.com/kube-rs/kube>, `Api::exec` with attached streams.

## Consequences

- Positive: a fake Backend shows each container Brood creates, so the mapping from a Definition
  is tested without an engine.
- Positive: a fake Backend tests placement and the tunnel's plumbing without an engine, and
  Podman and Kiri need no code of their own.
- Negative / trade-offs: the trait has to fit Kubernetes before Kubernetes code exists to check
  it. A Kubernetes Backend must map create and start onto a pod, which runs as soon as it is
  created, and it cannot offer a commit or a build in the same way.
- Follow-ups: where a Backend is chosen when a host has several engines.

## Enforcement

The unit tests of `brood-core` start a Workspace through a fake `Backend` and check the calls in
order: pull, create, start. A unit test of `brood-core` places the Brood Server through a fake
`Backend`. Both cite this ADR with a `Verifies:` marker. Clause 2 is review.
