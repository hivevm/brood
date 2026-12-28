# API-volumes-networks-watched-read-only: The UI shows the volumes and networks of the engine, with what uses them, and changes none of them

- **Status:** 🟢 accepted
- **Date:** 2026-12-09
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, the volumes and networks endpoints of the API, and the web UI

## Context

The UI shows the containers Brood did not start
([API-foreign-containers-started-stopped-removed](API-foreign-containers-started-stopped-removed.md)).
Their volumes and networks stay out of it, and a maintainer who asks which volume fills the disk, or
which containers share a network, switches to `docker volume ls`, `docker network ls`, and
`docker system df`. G-39 asks that the UI list each volume and network with the containers that use
it and the size of each volume, and offer no control that changes it. A non-goal and a forbidden
action of the specification keep every volume and network of the engine unchanged.

Forces:

- **The engine answers.** The Docker Engine API lists volumes and networks, and `/system/df`
  reads the size of each volume. Podman 6 answers all three on its Docker API.
- **A size costs.** `/system/df` walks each volume. On rootless Podman 6.2 with a volume of 23 GB
  it took 2.3 seconds, and Podman counts the images too, whatever type is asked. bollard 0.21
  cannot write the filter `type` into its query, so Docker counts its images, build cache, and
  containers too.
- **The list of containers names the users.** Each container of the list carries its mounts and
  its networks, so one list names what uses each volume and each network.
- **Brood creates two volumes.** It keeps the clones of Git URLs in `dc-projects` and the Features
  in `brood-features`, without a label. It creates no network.
- **Every UI uses the local API**
  ([API-ui-through-local-http-api](API-ui-through-local-http-api.md)).

On 2026-12-09 the maintainer chose to see every volume and network, Brood's own marked. Each one
shows its facts, the containers that use it, and the size of each volume. The view is kept live
over WebSocket and shown in sections of their own in the sidebar.

## Decision

We will show every volume and network of the engine, with what uses each, in streams that change
none of them.

1. **Backend.** The Backend lists every volume with its name, its plugin as `docker volume ls`
   shows it, its scope, mount point, time of creation, and labels. It lists every network with its
   id, name, its kind as `docker network ls` shows it, its scope, subnets and gateways, internal
   flag, time of creation, and labels. It reads the size of each volume where
   the engine tells it. Each container of its list carries the volumes it mounts and the networks
   it joins.
2. **Brood's own.** A volume is Brood's own when its name is `dc-projects` or `brood-features`.
3. **Volumes.** `GET /api/v1/volumes` is a WebSocket stream of the volumes. It asks the engine
   every second and sends the list when it changes. Each volume carries whether it is Brood's own
   and the containers that mount it, each with its id, name, and whether Brood started it. Every
   60 seconds the stream adds the size of each volume. Where the engine fails, it sends the error,
   as the events stream does.
4. **Networks.** `GET /api/v1/networks` is a WebSocket stream of the networks, asked every second
   and sent when it changes. Each network carries the containers that join it, named as the
   volumes stream names them. Where the engine fails, it sends the error.
5. **Read only.** The API offers no endpoint that creates, removes, prunes, connects, or
   disconnects a volume or network, and the web UI no control that does.
6. **UI.** The web UI lists the volumes and the networks in sections of their own below the
   containers, grouped by Compose project as the containers are. Choosing one shows its facts and
   the containers that use it. Choosing such a container shows it.

**Out of scope:**

- creating, removing, or pruning a volume or network;
- the files inside a volume;
- images of the engine;
- a command of the CLI for the same lists.

## Latitude

None.

## Alternatives considered

- **Only the volumes and networks Brood did not create** — Brood's two volumes would be missing
  where a maintainer asks what fills the disk.
- **A label on Brood's volumes** — the volumes created before it carry none, so their names
  decide either way.
- **The size with every list** — each second would cost 2.3 seconds of the engine.
- **The users from inspecting each network** — one request per network each second, where the
  list of containers names them in one.
- **One stream for both** — the two lists change apart and are shown apart. A stream each keeps
  each message to what it names.
- **A request per view instead of a stream** — the lists would stand still beside the live
  containers.

## Sources / Prior art

- Docker Engine API v1.53, *List volumes*, *List networks*, and *Get data usage information*
  (`/system/df`, whose volumes moved to `VolumeUsage.Items`) —
  <https://docs.docker.com/reference/api/engine/>; read from the types of bollard-stubs 1.53.
- Rootless Podman 6.2.1, asked on 2026-12-09: `/volumes`, `/networks`, and `/system/df` answer in
  the form above.
- `docker volume ls`, `docker network ls`, and `docker system df -v`, whose views this one follows.

## Consequences

- Positive: a maintainer sees which volume holds how much and what uses it, beside the containers.
- Positive: nothing in the UI can remove a volume.
- Negative / trade-offs: an engine whose `/system/df` answers in the form before API 1.52 gives no
  sizes; the UI shows none.
- Negative / trade-offs: each open volumes stream costs the engine one `/system/df` a minute, of
  every type, and one more each time the stream opens again.
- Follow-ups: removing an unused volume, where a maintainer needs it.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- A test of the Docker backend (`crates/brood-core/src/docker.rs`,
  `volumes_networks_and_their_users_read_as_the_engine_answers_them`) reads a volume, a network,
  and a container's mounts and networks from the engine's answers.
- A test of the API (`crates/brood-api/tests/api.rs`,
  `each_volume_is_listed_with_its_size_and_the_containers_that_mount_it`) lists through a fake
  Backend each volume with its size and the containers that mount it. The same test marks Brood's
  own volumes.
- A test of the API (`each_network_is_listed_with_the_containers_that_join_it`) lists through a
  fake Backend each network with the containers that join it.
- A test of the API (`the_volumes_and_networks_endpoints_answer_no_method_that_could_change_one`)
  answers every method but `GET` on the volumes and networks endpoints with `405`.
- A test of the API
  (`the_lists_are_sorted_by_name_and_stay_still_when_the_engine_answers_in_another_order`), which
  cites API-foreign-containers-started-stopped-removed too, sorts the lists by name, and sends
  none again where the engine answers the same entries in another order.

- A test of the page in a browser (`crates/brood-api/tests/page/mod.rs`,
  `the_containers_that_use_a_volume_are_facets_entries_and_brood_s_own_are_named`) finds the
  containers that use a volume listed, and the one chosen shown, for clause 6.

**Not mechanically decidable:** the rest of clause 6, the sections grouped by Compose project and
the facts shown. The review of each change to the web UI checks them.
