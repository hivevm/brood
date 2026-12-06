# ARC-remote-user-takes-host-ids: The remote user of a Workspace bound from a host folder takes the host user's UID and GID in the derived image

- **Status:** ⚪ superseded by [ARC-host-ids-under-every-engine](ARC-host-ids-under-every-engine.md)
- **Date:** 2026-11-30
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, every command that creates a Workspace from a host folder

## Context

A Workspace from a host folder binds that folder into the container
([API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md)).
Its files keep the host user's UID and GID there. An image's remote user has a UID of its own,
such as 1000 for `vscode` in the images of the Dev Containers project. Where the two differ, the
remote user writes nothing into the folder. Git refuses the repository as owned by another user:
`git config core.hooksPath .githooks`, which Brood's own definition runs at each start, ends with
"not in a git directory". A GitHub runner's user has the UID 1001.

The reference implementation changes the remote user's UID and GID to the host user's in an image
of its own, on Linux, by the property `updateRemoteUserUID`, which is `true` by default. Brood
already builds a derived image for the Features of a definition
([ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md)).

Under a rootless engine, the container's root is the host user. Every other UID of the container
maps to a subordinate UID of the host. No change of the remote user's UID inside the
image makes it the host user there.

## Decision

We will give the remote user of a Workspace from a host folder the host user's IDs in the derived
image, before its Features install.

1. **When.** Brood changes the IDs only where all of these hold:
   - the host is Linux;
   - the Workspace's source is a bind of a host folder;
   - the engine runs rootful;
   - the host user is not root, and the remote user is not root.
2. **Who.** The remote user is the one `install.sh` is told of as `_REMOTE_USER`: `remoteUser`,
   otherwise the container's user, otherwise the image's
   ([ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md)). It is found
   in `/etc/passwd` by its name, or by its UID where it is given as one, without a `:group`.
3. **How.** Brood runs a script as root in the installing container, before the first
   `install.sh`. It writes the UID and GID into the remote user's line of `/etc/passwd`, and the
   GID into each line of `/etc/group` with the old GID. It gives the user's home folder to the
   new IDs. This needs no `usermod`, which some images lack. A script that fails ends the build.
4. **What stays.** Where another user of the image holds the UID, nothing changes. Where another
   group holds the GID, or another user has the old GID as its primary group, the user keeps
   its GID. Where the image has no such user in `/etc/passwd`, nothing changes. Brood names each
   such case in the phase `not-applied`. The derived image keeps these lines in the label
   `brood.ids-kept`, so that each later `brood up` from the image names them too.
5. **Image.** A definition without Features gets a derived image as well, where clause 1 gives
   IDs, even where they equal the user's.
   The tag of the derived image hashes the UID and GID with the base, the users, and the
   Features. An image built for one host user serves no other.
6. **Order.** The IDs change before the Features install, so that each `install.sh` gives what
   it makes for the remote user to the new IDs.

**Out of scope:**

- a rootless engine, where a container user that is not root needs a mapping of the user
  namespace, such as Podman's `keep-id`;
- the property `updateRemoteUserUID`, which stays refused;
- a source in a volume, whose clone Brood gives to the remote user already
  ([ARC-git-urls-cloned-by-helper §5](ARC-git-urls-cloned-by-helper.md));
- macOS and Windows, whose engines share host folders under the container user's IDs.

## Latitude

None.

## Alternatives considered

- **No change of IDs** — Brood's own repository does not start on a host user with another UID
  than 1000, and the folder is read-only to the remote user.
- **Only `safe.directory` for the Workspace's folder** — git works, but the remote user still
  writes nothing into the folder, so `cargo build` fails at `target/`.
- **Change the IDs after the Features, as the reference implementation does** — a file a Feature
  gave to the remote user keeps the old UID, and the remote user writes there only through a
  group, where the Feature granted one.
- **`usermod` and `groupmod`** — absent from images such as Alpine's without the `shadow`
  package.
- **Run the container as the host user's UID** — the UID has no line in `/etc/passwd`, so the
  user has no name and no home, and the Features installed for the remote user are not its own.

## Sources / Prior art

- The property `updateRemoteUserUID` of the Dev Container JSON reference:
  <https://containers.dev/implementors/json_reference/#general-properties>.
- The reference implementation's image for it, which edits `/etc/passwd` and `/etc/group` with
  `sed`: <https://github.com/devcontainers/cli/blob/main/scripts/updateUID.Dockerfile>.
- Git's check of a repository's owner and `safe.directory`:
  <https://git-scm.com/docs/git-config#Documentation/git-config.txt-safedirectory>.
- The GitHub-hosted runner's user: <https://github.com/actions/runner-images>.

## Consequences

- Positive: a Workspace from a host folder writes into the folder and runs git there, whatever
  the host user's UID (G-3).
- Positive: Brood's own repository starts from its definition on a GitHub runner.
- Negative / trade-offs: each host user gets a derived image of its own, even without Features
  and even where the IDs stay. Each image with Features built before this decision is built
  once more, since its tag moves.
- Negative / trade-offs: under a rootless engine the remote user still writes nothing into the
  folder, unless it is root.
- Negative / trade-offs: a file of the image outside the home folder that belonged to the old UID
  keeps it.
- Follow-ups: the mapping of the user namespace under a rootless engine.

## Enforcement

Tests of `brood-core` on the fake Backend give a Workspace from a host folder the host user's IDs
before the first `install.sh`. They give none to a rootless engine, a source in a volume, or a
root user. They find the IDs in the tag, and the kept lines in the label. A test of the script
runs it on a copy of `/etc/passwd` and `/etc/group`. It keeps a taken UID, a taken GID, and a
shared primary group. The integration test in the job
`integration` starts Brood's own repository on the runner, whose user's UID is not 1000, and
finds `core.hooksPath` set by its `postStartCommand`. Each cites this ADR with a `Verifies:`
marker.
