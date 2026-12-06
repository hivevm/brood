# SEC-brood-places-its-server: Brood places the Brood Server into a Workspace itself, never through a Feature

- **Status:** ⚪ superseded by [SEC-server-placed-by-digest](SEC-server-placed-by-digest.md)
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-server/`, the definition of every Workspace Brood starts
- **Extends:** NUC-container-hides-host-daemon §3

## Context

Every Workspace needs a Brood Server whose version matches the client (G-1, G-2, *Threats*). Two
ways bring a binary into a Dev Container:

- A Dev Container Feature installs it at build time. A NUC project locks each Feature by its
  major tag ([NUC-container-hides-host-daemon §3](NUC-container-hides-host-daemon.md)). Adding a
  Brood Feature edits the project's definition and its lock, and the lock pins one version for
  every client that opens the container.
- Brood places it at run time: it uploads the binary through the engine's API, or mounts it. The
  definition of the project stays as it is, and the version always matches the client.

G-11 asks the same for a Dev Container without NUC, whose definition Brood does not own either.

## Decision

We will place the Brood Server into each Workspace at run time, from the client that connects, and
never add it to a Workspace's definition.

1. **Placement.** `brood-core` must place the Brood Server by uploading it through the Backend, or
   by mounting it read-only when it starts the Workspace.
2. **Path.** The binary must lie at `/opt/brood/<version>/brood-server`, where `<version>` is the
   version of the client that placed it.
3. **Reuse.** `brood-core` may reuse a binary already at that path only when its size and SHA-256
   digest match the binary the client carries.
4. **Definition untouched.** Brood must not add a Feature, a mount, or a lifecycle command to the
   `devcontainer.json` of a Workspace, nor edit its lock.
5. **Architecture.** `brood-core` must pick the binary for the architecture the engine reports for
   the container, and fail with a message naming it when it carries none.

**Out of scope:** where the client finds the binaries it carries; who owns `/opt/brood` in the
container.

## Latitude

None.

## Alternatives considered

- **A Dev Container Feature `brood-server`** — edits a definition Brood does not own, and the lock
  pins one version for every client. An unlocked Feature breaks
  [NUC-container-hides-host-daemon §3](NUC-container-hides-host-daemon.md).
- **Download inside the container from a release** — needs network access and a trust anchor in
  the container, and fails offline.
- **A sidecar container** — a second container per Workspace that shares its namespaces. It needs
  privileges the Workspace does not grant, and doubles what the engine manages.

## Sources / Prior art

- Docker Engine API, *Extract an archive of files or folders to a directory in a container* —
  <https://docs.docker.com/reference/api/engine/version/v1.47/#tag/Container/operation/PutContainerArchive>.
- VS Code Remote, the server it installs into a container on connect —
  <https://code.visualstudio.com/docs/devcontainers/containers#_system-requirements>.
- Dev Container Features — <https://containers.dev/implementors/features/>.

## Consequences

- Positive: any running Dev Container works without a change to its definition, and the server
  always matches the client.
- Negative / trade-offs: the first connect pays one upload, which Q-2 has to absorb. Each client
  version leaves a binary under `/opt/brood/` until the container goes.
- Follow-ups: removing binaries of old versions.

## Enforcement

The integration test of the first ticket places the server into a container whose definition
carries no Brood Feature. It checks the path of clause 2 and cites this ADR with a `Verifies:`
marker.
