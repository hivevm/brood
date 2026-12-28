# API-foreign-containers-started-stopped-removed: The UI shows the containers Brood did not start, and starts, stops, and removes one of them after a confirmation

- **Status:** 🟢 accepted
- **Date:** 2026-12-17
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, the containers endpoints of the API, and the web UI

## Context

Beside the Workspaces, an engine runs containers Brood did not start, such as a database of a
Compose stack or a Dev Container that VS Code started. G-38 asks that the UI list them with their
use and their logs, and start, stop, or remove one when the user confirms it. A maintainer who sees
there that a database hangs, or that an old container lies around, then needs no `docker stop` and
no `docker rm`.

Forces:

- **The *Non-Goals* draw a line.** They exclude a container runtime or orchestrator: Brood drives
  the engine a host already runs, and starts, stops, or removes a container it did not start only
  one at a time, when the user confirms it. They exclude taking over such a container as a
  Workspace too. The *Threats & Forbidden Actions* forbid such a change without a confirmation.
- **These containers belong to something else.** A Compose project or VS Code may have started
  one, and either may start it or create it again.
- **A removal cannot be undone.** What a container wrote outside its volumes goes with it.
- **A stop can be a removal.** The engine removes a container that was started with `--rm` as soon
  as it stops.
- **The engines answer differently.** For a running container that is removed without force, the
  Docker Engine API documents `409`. Podman's Docker API answers `500`.
- **The Backend removes by force**
  ([ARC-backends-open-to-new-operations §6](ARC-backends-open-to-new-operations.md)), which is
  right for a Workspace and too much for a container of someone else. It has no operation that
  stops a container.
- **The token already guards the engine.** Whoever holds the token of `brood serve` starts and
  removes Workspaces with it
  ([API-ui-through-local-http-api §5](API-ui-through-local-http-api.md)).

On 2026-12-17 the maintainer chose to start, stop, and remove these containers, each after a
confirmation. Only a stopped container is removed, and every volume stays. Each container is
changed by itself, those of a Compose project or of VS Code included.

## Decision

We will show every container Brood did not start, and start, stop, or remove one of them when the
user confirms it.

1. **Foreign.** A foreign container is one of the engine that carries neither the label
   `brood.workspace` nor `brood.helper`. It is never a Workspace: no command of Brood lists it,
   chooses it, or acts on it as one.
2. **Backend.** The Backend lists every container of the engine, stopped ones included. Each entry
   carries its id, name, image, state, status line, published ports, time of creation, and
   labels. The logs of a container follow from its last lines, whose number the caller gives.
   Three operations serve the changes:
   - It stops a container with the signal and the time to wait that the engine has for it.
   - It removes a container without force and keeps all its volumes, anonymous ones included.
   - It tells whether the engine removes a container once it stops.
3. **List.** `GET /api/v1/containers` is a WebSocket stream of the foreign containers. It asks the
   engine every second and sends the list when it changes. Every 5 seconds it adds to each running
   container its count as [API-workspace-usage §1](API-workspace-usage.md) reads it. Where the
   engine fails, it sends the error, as the events stream does.
4. **Logs.** `GET /api/v1/containers/{id}/logs` is a WebSocket stream of a foreign container's
   last 200 lines, then of each line it writes, until the client closes it. A container that is not
   foreign, or not there, is answered with `404` before the upgrade.
5. **Changes.** Three requests change one foreign container each:
   - `POST /api/v1/containers/{id}/start` starts it.
   - `POST /api/v1/containers/{id}/stop` stops it.
   - `DELETE /api/v1/containers/{id}` removes it.

   Each answers once the engine is done. Starting one that runs, or stopping one that is stopped,
   succeeds and changes nothing. A container that is not foreign, or not there, is answered with
   `404`. An engine that fails, or that takes longer than the Backend waits, is answered with
   `502`.
6. **Only a stopped one is removed.** The API must answer the removal of a container that runs, is
   paused, or restarts with `409` and leave it as it is. No parameter overrides that.
7. **A stop that removes.** Where the engine removes the container once it stops, the API must
   answer the stop with `409` and the field `removes` set to `true`. The container runs on. With
   `?remove=true` the API stops it all the same.
8. **UI.** The web UI lists the foreign containers apart from the Workspaces, with name, image,
   state, ports, and the count of each running one. Choosing one shows its details and follows its
   logs. The details offer to stop a container that runs, is paused, or restarts, and to start or
   remove any other.
9. **Confirmation.** The web UI must ask before each start, stop, and removal.
   - The question names the container, and its Compose project or project folder where it has one.
   - The question before a removal says that the files in the container are lost and that its
     volumes stay.
   - Where a stop is answered as clause 7 says, the UI asks again and says that the stop removes
     the container.

**Out of scope:**

- any other change of a foreign container, such as an exec, a restart, a pause, a kill, or a
  rename;
- changing a whole Compose project, or several containers, at once;
- a command of the CLI for the same list or the same changes;
- stopping a Workspace without removing it;
- the peaks of a foreign container, which no Brood Server reads inside it;
- adopting a foreign container as a Workspace, which the maintainer declined;
- changing images, volumes, and networks of the engine.

## Latitude

None.

## Alternatives considered

- **Watching alone** — an earlier decision showed these containers and changed none. It keeps every
  container of others safe from Brood. It did not stand: the maintainer sees the problem in the UI
  and has to leave it to act.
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
- **Start and stop without removal** — nothing would be lost for good. Old containers would stay
  until the maintainer removes them on the command line.
- **Removing a running container by force** — it saves a step. One wrong click could kill a
  database in the middle of a write, and a forced removal sends no signal it could react to.
- **Removing the anonymous volumes too, as `docker rm -v`** — no orphaned volume would stay. An
  image may keep its data in one without the user knowing of it.
- **Only containers started alone** — Compose and VS Code would never find one of theirs gone.
  Most containers beside the Workspaces belong to one of the two.
- **A whole Compose project at once** — it is what `docker compose stop` does. The order of the
  services stands in the Compose file, which Brood does not read.
- **A confirmation the API demands of every request** — a client would always send it, so it would
  protect nobody. The API refuses only what a caller may not expect, as it does for a Workspace
  with Sessions.
- **Trying the removal and passing on the engine's refusal** — Brood would read no state first.
  The engines answer with different statuses, and a client could not tell the refusal from a
  failure.
- **Reusing the Backend's forced removal after a look at the state** — the trait would stay as it
  is. A container started between the look and the removal would be killed.
- **Portainer, Podman Desktop, or lazydocker beside Brood** — they manage much more. The
  maintainer would keep a second tool open for three actions.

## Sources / Prior art

Read for this record on 2026-12-17:

- Docker Engine API, `api/swagger.yaml` of moby v28.0.0: *Start a container*, *Stop a container*,
  *Remove a container* with `v` and `force`, and `HostConfig.AutoRemove` —
  <https://github.com/moby/moby/blob/v28.0.0/api/swagger.yaml>.
- Podman, `containers_stop.go` and `containers.go` under `pkg/api/handlers/compat/` on `main`: the
  status of a stop of a stopped container and of a failed removal —
  <https://github.com/containers/podman/tree/main/pkg/api/handlers/compat>.

Known and not opened again:

- `docker ps -a`, `docker stats`, `docker logs --tail --follow`, `docker stop`, and `docker rm`,
  whose behavior this decision follows.
- Portainer, Podman Desktop, and lazydocker, which list, watch, and manage every container.

## Consequences

- Positive: a maintainer acts on a container where they see it, its logs beside it.
- Positive: no single request removes a running container, unless it says so for one started with
  `--rm`.
- Negative / trade-offs: Brood can now stop and remove what it did not create. What guards these
  containers is the token and the confirmation.
- Negative / trade-offs: Compose or VS Code may find a container of theirs stopped or gone, or
  start it again.
- Negative / trade-offs: where `brood serve` itself runs in a foreign container, such as a Dev
  Container, stopping that one ends `brood serve`. Brood does not detect this.
- Negative / trade-offs: anonymous volumes of a removed container stay and take space.
- Negative / trade-offs: a request to stop lasts as long as the container takes to end.
- Negative / trade-offs: the UI shows the logs of every container of the engine to whoever holds
  the token of `brood serve`, as `docker logs` shows them to whoever reaches the engine.
- Negative / trade-offs: each count holds a request to the engine for about a second, every 5
  seconds, for each running foreign container while the stream is open.
- The quality goals stay as they are. Q-1 concerns what a Workspace reaches, and no Workspace gets
  a new way to the engine. For Q-4, the state is read before a removal because the engines refuse
  it differently.
- Follow-ups: none.

## Enforcement

Tests of the API (`crates/brood-api/tests/api.rs`) use a fake Backend and cite this ADR with a
`Verifies:` marker:

- `the_containers_brood_did_not_start_are_listed_with_the_count_of_each_running_one`: the list
  holds only the containers that carry neither label, with their counts.
- `the_logs_of_a_foreign_container_follow_its_last_lines_and_any_other_is_missing`: the logs of a
  Workspace and of a missing container are answered with `404`. The last lines of a foreign one
  are read.
- `the_list_and_the_logs_of_containers_answer_no_method_that_could_change_one`: the list and the
  logs answer no method that changes a container.
- `a_foreign_container_is_started_stopped_and_removed_and_any_other_is_missing`: start, stop, and
  removal reach the Backend for a foreign container. They are answered with `404`, and reach it
  not, for a Workspace, a helper, and a missing container.
- `a_container_that_runs_is_paused_or_restarts_is_not_removed`: the removal of a running, a
  paused, and a restarting container is answered with `409` and does not reach the Backend.
- `a_stop_that_removes_the_container_is_refused_until_the_client_says_so`: the stop of a
  container the engine would remove is answered with `409` and `removes`, and reaches the Backend
  only with `remove=true`.
- `the_lists_are_sorted_by_name_and_stay_still_when_the_engine_answers_in_another_order`, which
  cites API-volumes-networks-watched-read-only too: the list is sorted by name, and is not sent
  again where the engine answers the same containers in another order.

A test of the Docker backend (`crates/brood-core/src/docker.rs`,
`a_container_of_the_engines_list_reads_as_docker_ps_shows_it`) reads a container of the engine's
list as `docker ps` shows it.

A test against an engine (`crates/brood-api/tests/engine.rs`,
`the_backend_stops_starts_and_removes_a_container_and_keeps_its_anonymous_volume`) cites this ADR
too. It stops a container, starts it again, and removes it. It finds an anonymous volume of it
still there, and finds the Backend's removal of a running container refused.

A test of the page in a browser (`crates/brood-api/tests/page/mod.rs`,
`the_containers_of_a_compose_project_are_a_group_of_facets_list_that_records_its_fold`) cites this
ADR too. It finds a Compose project's containers listed as a group, with the count of those that
run, and the container chosen shown, for clause 8.

**Not mechanically decidable:** the rest of clause 8, the offers of the details, and clause 9. The
review of each change to the web UI checks them.
