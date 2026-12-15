# API-engine-disk-space-shown-live: The API and the web UI show the used and the free space of the disks that hold the engine's data

- **Status:** 🟢 accepted
- **Date:** 2026-12-15
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, the disks endpoint of the API, and the web UI

## Context

Images, containers, and volumes fill the disk the engine keeps them on. A full disk stops builds
and Workspaces. The web UI can measure what one container holds
([API-container-storage-measured-on-demand](API-container-storage-measured-on-demand.md)), but a
large one takes up to a minute, so the UI cannot show it live. The maintainer asked whether Brood
can show how much space the partition has left.

No goal of the specification names the free space.

Forces:

- **The file system keeps the count.** `statvfs` answers the size and the free space of the file
  system that holds a path. It took under a millisecond on the maintainer's host, so it can be read
  every few seconds.
- **The engine names its folder.** The engine's info carries `DockerRootDir`. It is `/data/docker`
  on the maintainer's host, so a fixed path would be wrong. Podman fills the field with the root of
  its store.
- **One engine may use two disks.** A fresh install of Docker 29 or later keeps images and
  containers in containerd's store, in `/var/lib/containerd`, and volumes in its own folder. The
  engine does not report containerd's folder.
- **The folder may be out of sight.** An engine on another machine or in a virtual machine, such as
  Docker Desktop, names a folder this host does not have. So does an engine whose socket is passed
  into a container that runs `brood serve`, such as this repository's devcontainer.
- **A container's root may lie on the engine's disk.** With an overlay file system, what a container
  writes lands in a folder of the engine. `/proc/self/mountinfo` names it as the `upperdir` of `/`.
  In the devcontainer it is in `/data/docker/overlay2/`, and `statvfs` of `/` answers the numbers of
  the host's partition.
- **A read may hang.** A file system on a network mount that does not answer blocks whoever reads
  it.

On 2026-12-15 the maintainer chose the foot of the sidebar, a warning under 10 % of free space, and
no output in the CLI. The first build answered an empty list in the devcontainer, and the UI showed
nothing and gave no reason. The maintainer looked for the used space and did not find it. They then
asked for a display that works in the devcontainer, names the used space, and says why a number is
missing.

## Decision

We will show the size, the used space, and the free space of each disk that holds the engine's
data, read from its file system.

1. **Folders.** The Backend names the engine's data folders. They are the folder the engine reports
   and, where the engine reports containerd's store, `/var/lib/containerd`. It names none for an
   engine it does not reach through a Unix socket.
2. **Reading.** `brood serve` reads each folder's file system with `statvfs`. It must not read what
   the folders hold, start a container for it, or gain rights beyond its user's.
3. **In a container.** Where a folder does not exist for `brood serve`, it reads `/` in the folder's
   place. It does so only where `/` is an overlay whose `upperdir`, as `/proc/self/mountinfo` names
   it, lies in that folder. It must not read any other path in place of a folder.
4. **API.** `GET /api/v1/host/disks` answers a list with each folder's `path`. An entry holds in
   bytes the `total` of the file system, what is `used`, and what is `available` to a user without
   privileges. `used` is the total less all free blocks, as `df` counts it. Folders on one file
   system make one entry, under the folder the engine reports first.
5. **Without numbers.** A folder that cannot be read by clause 2 or 3 is an entry with its `path`
   alone. So is one whose read does not end within 2 seconds. An engine that names no folder is
   answered with an empty list, and one that fails with `502`.
6. **The web UI.** The foot of the sidebar shows each entry with numbers as a bar. The text names
   the used space first, then the free space and the total.
   - It is read again 5 seconds after each answer, while the page is visible.
   - Where less than 10 % of the total is available, the bar and the text turn red, and the text
     says that space is low.
   - The UI labels the bar "Engine partition". It says that the numbers count all that lies on the
     partition, and not the engine's data alone.
   - For an entry without numbers, it says that `brood serve` cannot read the folder, and names it.
   - Where the list is empty, it says that the engine is not reached through a local socket.

**Out of scope:**

- a command of the CLI, or a line in `brood stats`;
- other disks and partitions of the host, such as the one of a project folder;
- what the images, the volumes, and the build cache take up;
- freeing space, keeping a history, alerts outside the page, and an export to a collector.

## Latitude

None.

## Alternatives considered

- **The engine's own account, `docker system df`** — it names what images, containers, and volumes
  take up. It walks the files as the measurement of a container does, and it does not say what is
  free.
- **`statvfs` in a Workspace, through its Brood Server** — the root of a container lies on the
  engine's disk, so this works for an engine in a virtual machine as well. It needs a running
  Workspace and a new call in the protocol, and sees no disk that holds volumes alone.
- **A helper container that runs `df`** — it needs no running Workspace. It would create a container
  every few seconds.
- **The folder the engine reports alone** — it is simpler. On a fresh install of Docker 29 it can
  miss the disk that the images and containers fill.
- **The file system of `/`** — it needs no question to the engine. It is the wrong one wherever the
  engine's data lies on a disk of its own.
- **A warning at a fixed amount, such as 10 GiB** — it means the same for each disk. On a large disk
  it comes late, when a few builds already fill the rest.
- **Nothing where the numbers are missing** — it keeps the sidebar calm, and the first build did it.
  A maintainer cannot tell it from a fault or from an old build.
- **`/` in place of every folder that is missing** — it needs no look at the mounts. It would show
  the wrong disk for an engine on another machine or in a virtual machine.
- **The host's folder mounted into the devcontainer** — it needs no rule for containers. Each
  project would have to add the mount, and the folder differs from host to host.
- **The number beside the storage of a container alone** — it saves space in the sidebar. A
  maintainer would see it only after opening the details.

## Sources / Prior art

- Docker, *containerd image store with Docker Engine* —
  <https://docs.docker.com/engine/storage/containerd/>, as summarised by a search on 2026-12-15:
  the default of fresh installs since 29.0, its folder `/var/lib/containerd`, and that `data-root`
  does not move it.
- Podman 4.3.1, the Docker-compatible info —
  <https://sources.debian.org/src/libpod/4.3.1%2Bds1-8%2Bdeb12u1/pkg/api/handlers/compat/info.go>,
  as summarised by a search: `DockerRootDir` is the root of the store. Newer versions were not
  checked.
- bollard-stubs: `SystemInfo` carries `DockerRootDir` and `DriverStatus`. Its description warns that
  the values of `DriverStatus` are not stable.
- Measured on 2026-12-15 on the maintainer's host with Docker 29.1.3: one `statvfs` took 12 and 395
  microseconds, and the engine's info answered in 16 to 22 milliseconds.
- Measured on 2026-12-15 in this repository's devcontainer on that host: the `upperdir` of `/` was
  the one the engine reports for the container. `statvfs` answered the same numbers for `/` and for
  `/etc/hosts`, which the engine mounts from its data folder on the partition itself.

## Consequences

- Positive: a maintainer sees the disk run full before a build fails.
- Positive: the number is live, and costs the host next to nothing.
- Positive: the numbers show in a devcontainer on the engine's overlay as well.
- Negative / trade-offs: it does not say what fills the disk. The storage of a container, measured
  on its own, and the size of each volume do.
- Negative / trade-offs: an engine on another machine or in a virtual machine shows a reason and no
  numbers. So does a container whose `/` names no `upperdir` in the engine's folder, such as one on
  another storage driver.
- Negative / trade-offs: in a container, the disk of Docker's own folder has no numbers where the
  containers lie in containerd's store.
- Negative / trade-offs: an engine whose socket comes from elsewhere, with a data folder of the same
  path as the one that runs the container, would show the wrong disk.
- Negative / trade-offs: a containerd whose root was moved is missed, or its old folder is read.
  An engine that changes the values of `DriverStatus` has the same effect.
- Negative / trade-offs: some file systems keep a part for root, so an engine that runs as root can
  write a little more than the UI shows.
- Follow-ups: a goal of the specification for the free space; the folder Podman reports, checked on
  a real engine.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- A test of the Docker backend reads the folders from the engine's answer. It finds the engine's own
  alone, and containerd's beside it where the engine reports that store.
- A test of the API answers the bytes of a temporary folder through a fake Backend. Two folders of
  one file system make one entry.
- A test of the API answers a folder that is not there with its path alone, and answers `502` for an
  engine that fails.
- A unit test reads the `upperdir` of `/` from the text of a `mountinfo`. It accepts one in the
  engine's folder. It refuses one in another folder, and one in a folder whose name only starts the
  same. It refuses a root that is no overlay.
- A unit test gives up a read that hangs.

**Not mechanically decidable:** clause 6. The repository runs no test in a browser, so the review of
each change to the web UI checks what it shows.
