# API-container-storage-measured-on-demand: The API measures the disk storage of one container on request, and the web UI repeats that while it shows the container

- **Status:** 🟢 accepted
- **Date:** 2026-12-15
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, the storage endpoints of the API, and the web UI

## Context

The web UI shows the CPU and the memory of each Workspace and each foreign container, and the size
of each volume. It does not show what a container itself holds on the disk. A maintainer whose disk
fills up switches to `docker ps -s`. Builds and package installs in a Workspace or a Dev Container
write many gigabytes there, and a stopped container keeps them.

No goal of the specification names this storage. G-37 names the memory, G-38 the CPU and the memory
of a foreign container, and G-39 the size of a volume.

Forces:

- **The engine measures it.** Asked with `size`, the engine answers two numbers for a container:
  what its writable layer holds, and that together with its image.
- **A measurement reads the disk.** The engine walks the files of the writable layer. On the
  maintainer's host, with Docker 29.1.3 on `overlay2`, the list of 13 containers with their sizes
  took 48 and 55 seconds, against 0.01 seconds without them. One container alone took under 0.2
  seconds for five of eight, 1.1 and 3.2 seconds for two, and 28 seconds for one of 14.7 GB. A
  second measurement was faster for each, and took 23 seconds for the largest.
- **No counter exists.** The kernel counts the CPU and the memory of each container as it runs. For
  the files of a container on `overlay2` over ext4 nothing keeps such a count, so each number costs
  a walk.
- **The load is small but lasts.** The largest container was measured again on the same host, which
  has 24 cores. It took 21 seconds while the host had cores free, and 36 to 47 seconds while other
  work kept all of them busy. The host read about 1 GB from the disk during the first of these. The
  share of time in which some process waited for the disk rose from about 1 % to at most 5 %. The
  engine answered a plain inspect within 2 milliseconds meanwhile.
- **The streams ask every second.** The list of foreign containers is asked every second and the
  counts every 5 seconds
  ([API-foreign-containers-started-stopped-removed §3](API-foreign-containers-started-stopped-removed.md)).
- **The numbers mislead when added.** Containers of one image share its layers, so the sum of their
  totals counts the image more than once. Neither number holds volumes, bind mounts, or the logs
  the engine keeps.
- **Workspaces and foreign containers stay apart.** The endpoints under `/api/v1/containers` answer
  `404` for a Workspace
  ([API-foreign-containers-started-stopped-removed §4](API-foreign-containers-started-stopped-removed.md)).

On 2026-12-15 the maintainer chose to measure Workspaces and foreign containers alike, in the web UI
and the API alone. They first chose a measurement on a click. With that built, they asked for a
number that stays current. They then chose that the UI measures again by itself.

## Decision

We will measure the storage of one container only on request, and the web UI will repeat the
request while it shows the container.

1. **Backend.** The Backend asks the engine for one container with its size. It answers two
   numbers in bytes: `writable`, what the container's writable layer holds, and `total`, that
   together with its image. A number the engine does not report stays empty.
2. **API.** `GET /api/v1/workspaces/{name}/storage` measures a Workspace.
   `GET /api/v1/containers/{id}/storage` measures a foreign container. Both measure a stopped
   container too. Each answers once the engine has measured.
3. **Failures.** A container that is not there, or that belongs to the other endpoint, is answered
   with `404`. An engine that fails, or that takes longer than the Backend waits, is answered with
   `502`.
4. **On request alone.** No stream, no list, and no timer of the server may ask the engine for the
   storage of a container.
5. **The UI measures by itself.** The web UI measures the Workspace selected or the foreign
   container shown, while its details are open and the page is visible.
   - The first measurement starts once the details have been open for 2 seconds.
   - After each measurement of a container the UI must wait before it measures that container by
     itself again. The wait is 20 times as long as the measurement took, and at least 5 seconds.
     Closing the details does not shorten it.
   - A page must not run two measurements at once.
   - A stopped container is measured by itself once, and again only after it has run.
   - After a failure the UI must not measure that container by itself until the user clicks.
6. **What the UI shows.** The details also offer a button that measures at once.
   - The button is disabled while a measurement runs.
   - The UI shows both numbers with the time of the measurement.
   - The UI says that volumes, bind mounts, and logs are not counted, and that containers may share
     the image.
   - The UI keeps the last result of each container until the page is loaded again.

**Out of scope:**

- a command of the CLI, or a column of `brood stats`;
- the storage of images and of the build cache;
- freeing storage, such as removing a container or pruning;
- keeping a history, and alerts.

## Latitude

None.

## Alternatives considered

- **The size in the list of containers** — the list is asked every second, and one answer with the
  sizes took about 50 seconds.
- **A round in the background, such as once an hour** — the list would show each size without a
  click. Each round would read the disk for about 50 seconds, whether anyone looks or not.
- **A measurement on a click alone** — it costs the engine the least. The number grows old while
  the maintainer watches a build write, and they have to know that the button is there.
- **A measurement as soon as the details open** — it shows the number 2 seconds sooner. A maintainer
  who clicks through the containers would start long measurements they did not ask for.
- **A fixed interval** — it is simpler to explain. An interval short enough for a small container
  would keep the engine reading without a pause for a large one.
- **Quotas of the file system** — they would keep the count that is missing, so the number would be
  live. The engine's storage would have to move to a file system with quotas, and Brood would have
  to read them past the engine.
- **Foreign containers alone** — it is the smaller change. The Workspaces, where builds write,
  would lack the number.
- **One endpoint for every container** — it saves a route. It would blur the line between a
  Workspace and a foreign container that the other endpoints keep.
- **A stream that reports progress** — the engine reports none, so the stream would carry one
  message.
- **`du` in the container** — it needs a running container with that tool, and it counts the files
  of the image and of the mounts as well.
- **No measurement in Brood** — `docker ps -s` answers the question. It measures every container at
  once, and it leaves the maintainer to switch tools.

## Sources / Prior art

- Docker Engine API v1.51, *Inspect a container*, the query `size` and the fields `SizeRw` and
  `SizeRootFs` — <https://docs.docker.com/reference/api/engine/version/v1.51/>. It describes
  `SizeRootFs` as the read-only layers alone. The answers measured below include the writable layer,
  as the *virtual size* of the next source does.
- Docker, *Storage drivers*, section *Container size on disk* —
  <https://docs.docker.com/engine/storage/drivers/>: what `size` and `virtual size` count, what
  they leave out, and why their sum overestimates.
- Podman, the Docker-compatible inspect endpoint with its query `size` —
  <https://github.com/containers/podman/blob/main/pkg/api/server/register_containers.go>. Read in
  its source, not measured.
- bollard 0.21.1 and bollard-stubs 1.53.1: `InspectContainerOptions` carries `size`, and the client
  waits 120 seconds for an answer by default.
- Measured on 2026-12-15 on Docker 29.1.3 with `overlay2`: the list of 13 containers twice, and
  eight of them one by one, twice each. One running container grew by 66 bytes between two
  measurements, and both of its numbers grew by the same 66.
- The load, measured the same day on the same host: five measurements of the largest container, with
  `/proc/stat`, `/proc/diskstats`, and `/proc/pressure/io` read before and after each. Other work
  ran on the host, so the CPU time of a measurement could not be told apart.

## Consequences

- Positive: a maintainer sees which container fills the disk, a stopped one included, without
  another tool.
- Positive: the number of a small container follows its writes within seconds, without a click.
- Positive: a page that nobody looks at costs the engine nothing for it.
- Negative / trade-offs: a page left open on one running container keeps the engine measuring for up
  to about 5 % of the time. For the largest container measured, that is one measurement in 7 to 16
  minutes.
- Negative / trade-offs: each open page measures for itself, so two pages cost twice as much.
- Negative / trade-offs: the list cannot be sorted or compared by storage, since each container is
  measured on its own.
- Negative / trade-offs: a measurement of a large container reads the disk for up to a minute and
  may slow other work there. One that takes longer than 120 seconds fails. Whether the engine then
  stops reading is not known.
- Negative / trade-offs: a result grows old while the container writes; the time shown with it says
  so.
- Follow-ups: a goal of the specification for the storage of a container; the time on rootless
  Podman and on a mechanical disk, which nobody measured.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- A test of the Docker backend (`crates/brood-core/src/docker.rs`,
  `the_storage_reads_both_numbers_and_leaves_a_missing_one_empty`) reads both numbers from the
  engine's answer, and leaves a missing one empty.
- A test of the API (`crates/brood-api/tests/api.rs`,
  `the_storage_of_one_container_is_measured_stopped_or_not`) measures a Workspace and a foreign
  container through a fake Backend, a stopped one included.
- A test of the API
  (`a_storage_is_missing_for_a_container_of_the_other_kind_and_a_bad_gateway_when_it_fails`)
  answers `404` for a missing container and for one of the other endpoint, and `502` for an engine
  that fails.
- A test of the API (`no_stream_and_no_usage_measures_a_storage`) counts the measurements of a
  fake Backend. The streams and the usage endpoints cause none.

**Not mechanically decidable:** clauses 5 and 6. No test of the page in a browser
(`crates/brood-api/tests/page/`) covers them, so the review of each change to the web UI checks
when the UI measures and what it shows.
