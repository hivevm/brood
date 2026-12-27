# API-workspace-usage: Brood reports what a Workspace uses from the engine, its peaks from the container's cgroup, and its own processes from /proc

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, the command `brood stats`, the usage endpoints of the API, and the web UI

## Context

A maintainer who sizes a Dev Container asks what it uses: its CPU, its memory, its processes, and
the most of each while an agent compiles. G-37 asks `brood stats` and the UI to show each running
Workspace's use of CPU, memory, processes, and I/O, the peaks of one Workspace, and what Brood's
own processes use.

Forces:

- **The engine counts the moment.** Its statistics answer for now, as `docker stats` shows them,
  and keep no peak.
- **The kernel keeps the peaks.** The container's cgroup holds them in `memory.peak`,
  `pids.peak`, and `cpu.stat`, and `cpu.max` holds the limit of CPUs. Under cgroup v2, which
  Docker and Podman use by default, the container sees its own cgroup at `/sys/fs/cgroup`.
- **The Brood Server reads files already.** It reads files in the container for any client
  ([API-server-relay-and-listen-ports](API-server-relay-and-listen-ports.md)), so it reads these
  without a call of its own.
- **Brood's own processes run on the host.** `brood serve` and the brood daemon
  ([API-daemon-exposes-app-ports](API-daemon-exposes-app-ports.md)) run outside every container;
  the host's `/proc` counts them.
- **Every UI uses the local API**
  ([API-ui-through-local-http-api](API-ui-through-local-http-api.md)).

On 2026-12-07 the maintainer chose the peaks from the cgroup through the Brood Server, a line per
Workspace in the UI's list and the full values for the one selected, both asked every 5 seconds.
The maintainer chose to show Brood's own processes on the host as well.

## Decision

We will report a Workspace's use from the engine, its peaks from its cgroup, and Brood's own
processes from `/proc`.

1. **The engine's count.** The Backend asks the engine for one report of a container's
   statistics, after two samples, and reads it as `docker stats` does. The share of CPU counts 100
   for each CPU kept busy. The memory in use leaves out the page cache the kernel may drop. The
   limit of memory, the processes, and the bytes of network and block I/O are read as reported. A
   value the engine does not report stays empty.
2. **Peaks.** For one Workspace, Brood reads through its Brood Server `memory.peak`, `pids.peak`,
   the `usage_usec` of `cpu.stat`, and `cpu.max` in `/sys/fs/cgroup`. A file the kernel does not
   offer leaves its value empty. No call is added to the protocol. The files are read only where
   `/proc/<pid>/cgroup` of the Brood Server reads `0::/`. Elsewhere `/sys/fs/cgroup` is not the
   container's own, and the peaks stay empty.
   The Brood Server's own process in the container is read the same way, from `/proc/<pid>/` of
   the process id its Handshake names.
3. **API.** `GET /api/v1/usage` answers the engine's count of each running Workspace, read at
   once. `GET /api/v1/workspaces/{name}/usage` answers one Workspace's count with its peaks.
   `GET /api/v1/usage/brood` answers what `brood serve` and the brood daemon use.
4. **CLI.** `brood stats` shows each running Workspace's count in a table, and the daemon's use.
   `brood stats <container>` shows that container's count, its peaks, and its limit of CPUs.
5. **Brood's own processes.** Their resident memory, its peak, and their CPU time are read from
   `/proc/<pid>/status` and `/proc/<pid>/stat`. The daemon is found by its status.
6. **UI.** The web UI shows the count in its list of Workspaces, and the full values of the
   Workspace selected, with Brood's own processes. It asks again 5 seconds after each answer while
   the page is seen, and writes the values in place.

**Out of scope:**

- keeping a history, and alerts;
- the containers that build an image or install Features;
- an export to a collector of telemetry, which
  [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md) decides;
- hosts without `/proc`.

## Latitude

None.

## Alternatives considered

- **The engine's values alone** — no peak, so a build that briefly needs 6 GiB shows the 300 MiB
  of the moment after it.
- **An exec of `cat` for each peak** — a process in the container for each read, where the Brood
  Server reads the files already.
- **A call of its own in the protocol** — a new protocol version for what reading a file answers.
- **Each Workspace's peaks in the list** — a tunnel to each Workspace every 5 seconds, where the
  list needs the moment alone.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- Docker Engine API, *Get container stats based on resource usage*, and `docker stats`'s reading
  of it — <https://docs.docker.com/reference/api/engine/>.
- Linux, *Control Group v2*: `memory.peak`, `pids.peak`, `cpu.stat`, `cpu.max` —
  <https://docs.kernel.org/admin-guide/cgroup-v2.html>.
- `proc(5)`: `/proc/<pid>/status` and `/proc/<pid>/stat` —
  <https://man7.org/linux/man-pages/man5/proc.5.html>.

## Consequences

- Positive: a maintainer sees what a Workspace needs at its peak, and sizes its limits by it.
- Positive: Brood's own cost is shown beside its Workspaces': its processes on the host, and the
  Brood Server's share of each Workspace.
- Negative / trade-offs: each count waits about a second for the engine's second sample.
- Negative / trade-offs: under cgroup v1, the peaks stay empty. So does each file an older kernel
  does not offer: `memory.peak` came with Linux 5.19, and `pids.peak` later.
- Negative / trade-offs: each round of the UI for the Workspace selected opens a tunnel, a process
  in the container, which the count of its processes includes.
- Follow-ups: a history of the counts, where a maintainer needs one.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- A unit test of `brood-core` (`crates/brood-core/src/docker.rs`,
  `a_report_of_the_engine_reads_as_docker_stats_reads_it`) reads a report of the engine as
  `docker stats` does.
- Unit tests of `brood-api` (`crates/brood-api/src/usage.rs`) read the limit of CPUs from
  `cpu.max`, a process from `/proc`, and the root of the cgroup namespace.
- A test of the API (`crates/brood-api/tests/api.rs`,
  `the_usage_of_each_running_workspace_and_the_peaks_of_one_are_answered`) answers each running
  Workspace's count and one Workspace's peaks.
- An engine test (`crates/brood-cli/tests/workspaces.rs`) runs `brood stats` on a Workspace and
  reads its use, its peaks, and its limit of CPUs.

**Not mechanically decidable:** clause 6. No test of the page in a browser
(`crates/brood-api/tests/page/`) covers it, so the review of each change to the web UI checks the
UI's display and its interval.
