# ARC-backends-start-containers: Container platforms sit behind one Backend trait that also pulls, creates, and starts containers

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`
- **Supersedes:** [ARC-backends-behind-one-trait](ARC-backends-behind-one-trait.md)

## Context

ARC-backends-behind-one-trait put every container platform behind one `Backend` trait. Its trait
lists, inspects, uploads, and execs. It left the start of a Workspace out of scope, since the
`devcontainer` CLI was to start it.

Brood now starts a Workspace itself
([API-brood-interprets-devcontainer-json §1](API-brood-interprets-devcontainer-json.md)).
`brood-core` must start the container from the Definition through the Backend. The trait
therefore needs three more operations: pull an image, create a container, and start it. The
Brood Server also needs the Definition's `remoteEnv`, so an exec must carry an environment.

The reasons of the superseded ADR stand. The Docker Engine API through `bollard` reaches Docker,
Podman, and Kiri. A fake Backend tests what Brood decides without an engine.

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

**Out of scope:** stopping and removing a container; choosing a Backend per Workspace.

## Latitude

None.

## Alternatives considered

- **One operation that starts a Workspace from the Definition** — fewer calls in the trait, but
  each Backend would repeat the mapping from the Definition. A fake Backend could no longer show
  which container Brood asked for.
- **Shelling out to the `docker` CLI**, as weighed in the superseded ADR — needs the CLI on the
  host and parses text.
- **No trait until Kubernetes comes** — every caller would bind to `bollard`, and tests would need
  a real engine.

## Sources / Prior art

- bollard — <https://github.com/fussybeaver/bollard>, release 0.21.1, `create_image`,
  `create_container`, `start_container`.
- Docker Engine API, *Create an image* and *Create a container* —
  <https://docs.docker.com/reference/api/engine/>.
- The superseded [ARC-backends-behind-one-trait](ARC-backends-behind-one-trait.md).

## Consequences

- Positive: a fake Backend shows each container Brood creates, so the mapping from a Definition
  is tested without an engine.
- Negative / trade-offs: the trait grows to seven operations. A Kubernetes Backend must map
  create and start onto a pod, which runs as soon as it is created.
- Follow-ups: stopping and removing a Workspace.

## Enforcement

The unit tests of `brood-core` start a Workspace through a fake `Backend` and check the calls in
order: pull, create, start. They cite this ADR with a `Verifies:` marker. Clause 2 is review.
