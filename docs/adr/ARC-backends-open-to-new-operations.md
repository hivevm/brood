# ARC-backends-open-to-new-operations: Container platforms sit behind one Backend trait that creates, starts, and removes containers, and grows by the ADRs that need an operation

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`

## Context

Brood lists Workspaces, places the Brood Server, and opens an Exec Tunnel (G-1, G-8). It starts a
Workspace itself from the Definition
([API-definition-subset-grown-by-adrs §1](API-definition-subset-grown-by-adrs.md)),
so `brood-core` pulls an image, creates the container, and starts it. The Brood Server needs the
Definition's `remoteEnv`, so an exec carries an environment.

Docker, Podman, and Kiri offer a Docker-compatible API (*Constraints*, Q-4). `bollard` is the
maintained asynchronous client of the Docker Engine API in Rust. It speaks to a Unix socket, a
named pipe, or TCP, so it reaches Podman's and Kiri's compatible sockets too. Kubernetes is a
non-goal for now, but the vision keeps it open. `kube` is the Kubernetes client of the Rust
ecosystem, and a pod's exec offers the same attached standard streams.

The trait offers the operations of clause 1 at least, and `brood rm` removes a Workspace's
container (G-16). Other decisions add the operations they need:

- a build ([ARC-images-built-from-dockerfile §5](ARC-images-built-from-dockerfile.md));
- a commit and an image's inspection
  ([ARC-features-fetched-and-committed §5](ARC-features-fetched-and-committed.md),
  [ARC-features-fetched-and-committed §7](ARC-features-fetched-and-committed.md));
- whether the engine runs rootless and maps by `keep-id`
  ([ARC-host-ids-for-remote-user §1](ARC-host-ids-for-remote-user.md),
  [ARC-host-ids-for-remote-user §2](ARC-host-ids-for-remote-user.md));
- whether the engine enforces SELinux
  ([SEC-selinux-off-and-no-relabel §1](SEC-selinux-off-and-no-relabel.md));
- the engine's capacity
  ([API-host-requirements-checked-not-enforced](API-host-requirements-checked-not-enforced.md));
- a container's usage ([API-workspace-usage §1](API-workspace-usage.md));
- a container's logs as it writes them
  ([OPS-one-collector-shown-per-signal §6](OPS-one-collector-shown-per-signal.md));
- removing a container (G-16), and volumes, waits, and the stat of a file for the helper
  containers.

None of them changes a decision of this ADR.

## Decision

We will put every container platform behind one `Backend` trait that grows with the ADRs that
need an operation, and implement the Docker API through `bollard` first.

1. **Trait.** `brood-core` must define a `Backend` trait with at least these operations:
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
5. **Growth.** An operation joins the trait in the change that an accepted ADR needs it for. That
   ADR names what the operation does; the trait's documentation names that ADR.
6. **Removal.** The trait must remove a container, running or not, with what runs in it. The
   Docker Backend removes it by force and keeps its named volumes and its image.

**Out of scope:**

- stopping a container without removing it;
- choosing a Backend per Workspace.

## Latitude

None.

## Alternatives considered

- **One operation that starts a Workspace from the Definition** — fewer calls in the trait, but
  each Backend would repeat the mapping from the Definition. A fake Backend could no longer show
  which container Brood asked for.
- **A closed list of operations** — an earlier decision listed seven operations as the ones Brood
  needs, and left stopping and removing a container out of scope. Every ADR that needed another one
  would have to supersede it, though none changes a decision of it, and the list was out of date as
  soon as the first build came.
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

The unit tests of `brood-core` in `crates/brood-core/src/workspace.rs` start a Workspace through
a fake `Backend` and check the calls in order: pull, create, start. A unit test in
`crates/brood-core/src/place.rs` places the Brood Server through a fake `Backend`. The unit test
`remove_takes_the_container_and_the_current_workspace_with_it` in
`crates/brood-core/src/workspace.rs` removes a Workspace's container through a fake `Backend`
(clause 6). These cite this ADR with a `Verifies:` marker. The integration test
`crates/brood-cli/tests/git_sources.rs`, which cites G-16, removes one from a real engine with
`--force` and keeps its clone. Clauses 2 and 5 are review.
