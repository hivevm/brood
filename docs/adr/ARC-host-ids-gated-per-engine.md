# ARC-host-ids-gated-per-engine: The remote user takes the host user's IDs under a rootful engine and under rootless Podman, and a required check measures each engine

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, the jobs `integration`, `podman`, and `kiri` of `.github/workflows/checks.yml`, every command that creates a Workspace from a host folder
- **Supersedes:** [ARC-host-ids-under-every-engine](ARC-host-ids-under-every-engine.md)

## Context

[ARC-remote-user-takes-host-ids](ARC-remote-user-takes-host-ids.md) gives the remote user of a
Workspace from a host folder the host user's UID and GID in the derived image, so that the user
writes into the bound folder and git takes the repository as its own. It leaves a rootless engine
out of scope. Under a rootless engine, the container's root is the host user, and every other UID
of the container maps to a subordinate UID of the host. The remote user then writes nothing into
the folder.

Podman, rootless, offers the user namespace `keep-id`: the host user keeps its UID in the
container, and root and the other UIDs map to subordinate ones. Once the remote user has the host
user's UID in the image, `keep-id` makes it the host user. Rootless Docker offers no such mapping.

Q-4 asks that Brood work with Docker and Podman. The work so far ran on the runner's Docker alone.
A design revision found it unmeasured whether Podman's commit keeps a derived image's config, and
what a Workspace under rootless Podman can write. A GitHub runner has Podman installed.

This ADR supersedes [ARC-host-ids-under-every-engine](ARC-host-ids-under-every-engine.md) in its
clause 8 alone. Every other clause stands as it was.

- **What changed.** Q-4 names Docker, rootful and rootless Podman, and Kiri, measured by the CI
  matrix. The workflow `podman.yml` measured Podman, and the workflow `kiri.yml` measured Kiri.
  Neither was a required check, so a pull request that broke Brood on Podman or Kiri still merged.
  On 2026-12-07 the maintainer decided that the measure of every engine Q-4 names blocks a merge.
- **Where a required check lives.** The required checks of `CONTRIBUTING.md` are the jobs of the
  workflow `checks.yml`
  ([NUC-checks-are-bash §5](NUC-checks-are-bash.md)). The rule `docs/check-lists` of
  `scripts/check-docs.sh` holds that list. A job of another workflow cannot be named there.
- **Kiri.** No ADR named the Kiri job so far. The CI runs Kiri as a systemd service of root, and
  its engine reports no `rootless` option. Clause 1 then gives the IDs under Kiri as under any
  rootful engine. Its measure joins clause 8 for that reason.

## Decision

We will give the remote user the host user's IDs under rootful engines and rootless Podman, and
gate a merge on each engine of Q-4.

1. **When.** Brood changes the IDs only where all of these hold:
   - the host is Linux;
   - the Workspace's source is a bind of a host folder;
   - the engine runs rootful, or it is Podman and runs rootless;
   - the host user is not root, and the remote user is not root.
2. **keep-id.** Under rootless Podman, where the remote user took the IDs, the Workspace's
   container runs in the user namespace `keep-id`. The containers that fetch Features, install
   them, and clone keep the engine's own namespace.
3. **Who.** The remote user is the one `install.sh` is told of as `_REMOTE_USER`: `remoteUser`,
   otherwise the container's user, otherwise the image's
   ([ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md)). It is found
   in `/etc/passwd` by its name, or by its UID where it is given as one, without a `:group`.
4. **How.** Brood runs a script as root in the installing container, before the first
   `install.sh`. It writes the UID and GID into the remote user's line of `/etc/passwd`, and the
   GID into each line of `/etc/group` with the old GID. It gives the user's home folder to the
   new IDs. This needs no `usermod`, which some images lack. A script that fails ends the build.
5. **What stays.** Where another user of the image holds the UID, nothing changes. Where another
   group holds the GID, or another user has the old GID as its primary group, the user keeps
   its GID. Where the image has no such user in `/etc/passwd`, nothing changes. Brood names each
   such case in the phase `not-applied`. The derived image keeps these lines in the label
   `brood.ids-kept`, so that each later `brood up` from the image names them too.
6. **Image.** A definition without Features gets a derived image as well, where clause 1 gives
   IDs, even where they equal the user's. The tag of the derived image hashes the UID and GID with
   the base, the users, and the Features. An image built for one host user serves no other.
7. **Order.** The IDs change before the Features install, so that each `install.sh` gives what
   it makes for the remote user to the new IDs.
8. **Measure.** The workflow `checks.yml` runs Q-4's checklist on each engine Q-4 names, in these
   jobs:
   - `integration` on Docker;
   - `podman` on rootful and on rootless Podman, one entry of its matrix each;
   - `kiri` on Kiri.

   Each check run of these jobs must be a required check of `CONTRIBUTING.md`. The checklist
   starts a Workspace with a Feature and finds the derived image's entrypoint, command, and
   environment kept. It finds a file the remote user writes into the folder owned by the host user.

**Out of scope:**

- rootless Docker, which has no `keep-id`;
- the property `updateRemoteUserUID`, which stays refused;
- a source in a volume, whose clone Brood gives to the remote user already
  ([ARC-git-urls-cloned-by-helper §5](ARC-git-urls-cloned-by-helper.md));
- macOS and Windows, whose engines share host folders under the container user's IDs;
- Docker Desktop for Linux, which the CI does not offer;
- the settings of the ruleset on `main`, which a maintainer sets by `CONTRIBUTING.md`.

## Latitude

None.

## Alternatives considered

- **Keep rootless engines out of scope** — a Workspace from a host folder under rootless Podman,
  the engine of many Linux hosts, writes nothing into its folder.
- **`keep-id:uid=<the remote user's UID>` without changing the IDs in the image** — Brood would
  read the remote user's UID from the image first. The changed IDs serve the rootful engines
  already, and one path serves both.
- **Run the Workspace as root under a rootless engine** — the container's root is the host user,
  but every tool and Feature set up for the remote user would run as another user.
- **A checklist on the maintainer's host in place of a CI job** — a measure no pull request
  repeats.
- **Keep `podman.yml` and `kiri.yml`, and call them from jobs of `checks.yml`** — a called
  workflow's check runs report as `<job> / <called job>`. The rule `docs/check-lists` of
  `scripts/check-docs.sh` reads neither that name nor a job that only calls a workflow. Neither
  does `scripts/sensor-repo-settings.sh`. Both scripts come from the template, which the project
  has not changed so far.
- **Keep the Podman and Kiri measures optional** — Q-4 says the CI matrix measures it, while a
  pull request that breaks Podman or Kiri still merges. The measure then reports and gates
  nothing.

## Sources / Prior art

- Podman's user namespace modes, `keep-id` among them:
  <https://docs.podman.io/en/latest/markdown/podman-run.1.html#userns-mode>.
- The reference implementation's image for `updateRemoteUserUID`:
  <https://github.com/devcontainers/cli/blob/main/scripts/updateUID.Dockerfile>.
- GitHub's names of required checks, a reusable workflow's as `<job name> / <reusable job name>`:
  <https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/troubleshooting-rules>.

## Consequences

- Positive: a Workspace from a host folder writes into it under Docker, rootful Podman, and
  rootless Podman (Q-4).
- Positive: a pull request that breaks Q-4's checklist on Podman or Kiri no longer merges.
- Negative / trade-offs: under `keep-id`, the container's root is a subordinate UID, not the host
  user. Where neither `containerUser` nor the image names a user, Podman runs the container as the
  host user's UID, which the remote user holds. Brood's own execs name their user, so they run as
  before.
- Negative / trade-offs: the jobs `podman` and `kiri` take three runners for up to 30 minutes
  each. They run wherever `checks.yml` runs: on each pull request, on each push to `main`, on
  the weekly schedule, and when started by hand.
- Negative / trade-offs: a fault of Kiri's own, a young engine, blocks every merge until it is
  worked around or Kiri's pin moves.
- Follow-ups: rootless Docker; Docker Desktop for Linux; a check of the template that reads the
  check runs of a called workflow.

## Enforcement

A test of `brood-core` on the fake Backend gives the IDs and `keep-id` under rootless Podman, and
neither under rootless Docker. The integration test of Q-4's checklist runs in the jobs
`integration`, `podman`, and `kiri` of `checks.yml`. Each test cites this ADR with a `Verifies:`
marker. The rule `docs/check-lists` of `scripts/check-docs.sh` fails where one of these jobs is
missing from the required checks of `CONTRIBUTING.md`.

**Not mechanically decidable:** which entries of the matrix of `podman` the required checks name.
The rule reads the name before a matrix's values alone, so a review checks that both entries stay
listed.
