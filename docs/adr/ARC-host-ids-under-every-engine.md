# ARC-host-ids-under-every-engine: The remote user takes the host user's IDs under a rootful engine and under rootless Podman, which maps the host user by keep-id

- **Status:** ⚪ superseded by [ARC-host-ids-gated-per-engine](ARC-host-ids-gated-per-engine.md)
- **Date:** 2026-11-30
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `.github/workflows/podman.yml`, every command that creates a Workspace from a host folder
- **Supersedes:** [ARC-remote-user-takes-host-ids](ARC-remote-user-takes-host-ids.md)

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

## Decision

We will give the remote user the host user's IDs under rootful engines and rootless Podman, whose
Workspace runs in the user namespace `keep-id`.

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
8. **Measure.** The workflow `podman.yml` runs Q-4's checklist on rootful and on rootless
   Podman, as the job `integration` runs it on Docker. The checklist starts a Workspace with a
   Feature and finds the derived image's entrypoint, command, and environment kept. It finds a
   file the remote user writes into the folder owned by the host user.

**Out of scope:**

- rootless Docker, which has no `keep-id`;
- the property `updateRemoteUserUID`, which stays refused;
- a source in a volume, whose clone Brood gives to the remote user already
  ([ARC-git-urls-cloned-by-helper §5](ARC-git-urls-cloned-by-helper.md));
- macOS and Windows, whose engines share host folders under the container user's IDs;
- Docker Desktop for Linux, which the CI does not offer.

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

## Sources / Prior art

- Podman's user namespace modes, `keep-id` among them:
  <https://docs.podman.io/en/latest/markdown/podman-run.1.html#userns-mode>.
- The reference implementation's image for `updateRemoteUserUID`:
  <https://github.com/devcontainers/cli/blob/main/scripts/updateUID.Dockerfile>.

## Consequences

- Positive: a Workspace from a host folder writes into it under Docker, rootful Podman, and
  rootless Podman (Q-4).
- Positive: each pull request measures Podman, rootful and rootless.
- Negative / trade-offs: under `keep-id`, the container's root is a subordinate UID, not the host
  user. Where neither `containerUser` nor the image names a user, Podman runs the container as the
  host user's UID, which the remote user holds. Brood's own execs name their user, so they run as
  before.
- Negative / trade-offs: the workflow `podman.yml` adds minutes to every pull request.
- Follow-ups: rootless Docker; Docker Desktop for Linux.

## Enforcement

A test of `brood-core` on the fake Backend gives the IDs and `keep-id` under rootless Podman, and
neither under rootless Docker. The integration test of Q-4's checklist runs in the job
`integration` on Docker, and in the workflow `podman.yml` on rootful and rootless Podman. Each
cites this ADR with a `Verifies:` marker.
