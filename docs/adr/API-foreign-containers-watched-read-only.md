# API-foreign-containers-watched-read-only: The UI shows the containers Brood did not start, with their use and their logs, and changes none of them

- **Status:** ⚪ superseded by API-foreign-containers-started-stopped-removed
- **Date:** 2026-12-09
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, the containers endpoints of the API, and the web UI

## Context

A maintainer who runs Workspaces beside other containers asks what those others do: a database, a
Compose stack, or a Dev Container that VS Code started. Today the UI shows only Workspaces
([ARC-workspaces-recorded-as-container-labels §2](ARC-workspaces-recorded-as-container-labels.md)),
and the maintainer switches to `docker ps`, `docker stats`, and `docker logs` to see the rest.

No goal of the specification names these containers. G-10 and G-29 name Workspaces alone. The
*Non-Goals* exclude a container runtime or orchestrator, which a view that changes nothing is not.

Forces:

- **The engine answers for every container.** The Backend lists containers by a label
  ([ARC-backends-open-to-new-operations §1](ARC-backends-open-to-new-operations.md)). The same
  call without the label lists every container of the engine.
- **The counts exist.** The Backend reads one container's use as `docker stats` does
  ([API-workspace-usage §1](API-workspace-usage.md)), and follows a container's logs.
- **Brood marks its own containers.** A Workspace carries `brood.workspace`, and a container that
  clones a Git URL or builds an image carries `brood.helper`.
- **Adoption was declined.** On 2026-11-29 the maintainer decided that Brood takes over no Dev
  Container it did not start: `brood ls` and `brood use` stay with Workspaces.
- **Every UI uses the local API**
  ([API-ui-through-local-http-api](API-ui-through-local-http-api.md)).

On 2026-12-09 the maintainer chose a view that only watches. It lists every such container,
stopped ones included, with its use of CPU and memory and its logs, kept live over WebSocket, in
the web UI and the API alone.

## Decision

We will show every container Brood did not start, with its use and its logs, in streams that
change no container.

1. **Foreign.** A foreign container is one of the engine that carries neither the label
   `brood.workspace` nor `brood.helper`. It is never a Workspace: no command of Brood lists it,
   chooses it, or acts on it as one.
2. **Backend.** The Backend lists every container of the engine, stopped ones included. Each entry
   carries its id, name, image, state, status line, published ports, time of creation, and
   labels. The logs of a container follow from its last
   lines, whose number the caller gives.
3. **List.** `GET /api/v1/containers` is a WebSocket stream of the foreign containers. It asks the
   engine every second and sends the list when it changes. Every 5 seconds it adds to each running
   container its count as [API-workspace-usage §1](API-workspace-usage.md) reads it. Where the
   engine fails, it sends the error, as the events stream does.
4. **Logs.** `GET /api/v1/containers/{id}/logs` is a WebSocket stream of a foreign container's
   last 200 lines, then of each line it writes, until the client closes it. A container that is not
   foreign, or not there, is answered with `404` before the upgrade.
5. **Read only.** The API offers no endpoint that starts, stops, removes, or execs in a foreign
   container, and the web UI no control that does.
6. **UI.** The web UI lists the foreign containers apart from the Workspaces, with name, image,
   state, ports, and the count of each running one. Choosing one shows its details and follows its
   logs.

**Out of scope:**

- starting, stopping, or removing a foreign container, which a later ADR may decide;
- a command of the CLI for the same list;
- the peaks of a foreign container, which no Brood Server reads inside it;
- adopting a foreign container as a Workspace, which the maintainer declined;
- images, volumes, and networks of the engine.

## Latitude

None.

## Alternatives considered

- **Start, stop, and remove as well** — Brood would change containers it did not create, such as
  a database a Compose stack holds, and would become the container manager the *Non-Goals*
  exclude. Portainer, Podman Desktop, and lazydocker do that already.
- **Running containers alone** — a container that exited is where a maintainer most wants its
  logs.
- **A request per view instead of a stream** — the list would stand still until reloaded, unlike
  the Workspaces beside it.
- **The count of every container in the first message** — each count waits about a second for the
  engine's second sample, so the list would wait for the slowest count.
- **A command `brood containers`** — `docker ps` stands beside the CLI already.
- **Foreign as lacking `brood.workspace` alone** — a container that clones a Git URL or builds an
  image would show for a moment and vanish.
- **Every container, Workspaces included, in one list** — a Workspace would show twice in the UI.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- Docker Engine API, *List containers*, *Get container stats*, and *Get container logs* with
  `tail` and `follow` — <https://docs.docker.com/reference/api/engine/>.
- `docker ps -a`, `docker stats`, and `docker logs --tail --follow`, whose views this one follows.
- Portainer, Podman Desktop, and lazydocker, which list, watch, and manage every container.

## Consequences

- Positive: a maintainer sees the containers beside the Workspaces, their use, and their logs, in
  one place.
- Positive: nothing in the UI can stop a container Brood did not start.
- Negative / trade-offs: the UI shows the logs of every container of the engine to whoever holds
  the token of `brood serve`, as `docker logs` shows them to whoever reaches the engine.
- Negative / trade-offs: each count holds a request to the engine for about a second, every 5
  seconds, for each running foreign container while the stream is open.
- Follow-ups: a goal of the specification for this view; managing a foreign container, where a
  maintainer needs it.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- A test of the API (`crates/brood-api/tests/api.rs`) lists through a fake Backend only the
  containers that carry neither label, with their counts.
- A test of the API answers `404` for the logs of a Workspace and of a missing container. It
  reads the last lines of a foreign one.
- A test of the API answers every method but `GET` on the containers endpoints with `405`.

**Not mechanically decidable:** clause 6. The UI's display is checked by the review of each change
to the web UI.
