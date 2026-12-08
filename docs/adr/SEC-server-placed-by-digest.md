# SEC-server-placed-by-digest: Brood places the Brood Server itself, at a path that names its version and digest

- **Status:** 🟢 accepted
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-server/`, the definition of every Workspace Brood starts
- **Extends:** NUC-container-hides-host-daemon §3

## Context

Every Workspace needs a Brood Server whose version matches the client (G-1, G-2). The
specification's *Threats & Forbidden Actions* forbid placing a Brood Server binary that does not
match the version of the client that placed it. G-9 asks the same for a Dev Container without
NUC, whose Definition Brood does not own.

Two ways bring a binary into a Dev Container:

- A Dev Container Feature installs it at build time. A NUC project locks each Feature by its
  major tag ([NUC-container-hides-host-daemon §3](NUC-container-hides-host-daemon.md)). A Brood
  Feature would edit the project's Definition and its lock, and the lock pins one version for
  every client that opens the container.
- Brood places it at run time, by an upload through the engine's API. The Definition stays as it
  is, and the version always matches the client.

The Brood Server outlives its tunnel
([API-server-relay-and-listen-ports](API-server-relay-and-listen-ports.md)), and a tunnel opens for
each command and for each poll of the UI's list of Sessions. A check for the placed binary therefore
runs every few seconds. The engine's API tells the size of a path by a stat, but no digest. A
comparison of digests would download the whole binary, several MB, on each tunnel. A binary whose
path names the digest of the client's binary is that binary, so one stat answers what a download
would. Q-2 bounds `brood ping`, the first upload included, at 2 seconds.

## Decision

We will place the Brood Server at run time, at a path that names its version and digest.

1. **Placement.** `brood-core` must place the Brood Server by uploading it through the Backend.
2. **Path.** The binary must lie at `/opt/brood/<version>-<digest>/brood-server`.
   - `<version>` is the version of the client that placed it.
   - `<digest>` is the first 16 hexadecimal digits of the SHA-256 of the binary.
3. **Reuse.** `brood-core` must reuse a binary at that path where the engine's stat of it reports
   the size of the binary the client carries. Otherwise it must upload the binary.
4. **No stat.** Where the engine answers the stat with an error, `brood-core` must download the
   placed binary and compare its bytes with the binary the client carries.
5. **Definition untouched.** Brood must not add a Feature, a mount, or a lifecycle command to the
   `devcontainer.json` of a Workspace, nor edit its lock.
6. **Architecture.** `brood-core` must pick the binary for the architecture the engine reports for
   the container, and fail with a message naming it when it carries none.

**Out of scope:** where the client finds the binaries it carries; who owns `/opt/brood` in the
container; removing binaries of old versions.

## Latitude

None.

## Alternatives considered

- **A path that names the version alone, reuse by size and digest** — an earlier decision placed
  the binary at `/opt/brood/<version>/brood-server`, by an upload or a read-only mount, and reused
  it where its size and SHA-256 matched the client's. It did not stand: the engine tells no
  digest, so every tunnel downloaded the placed binary to compare it. Two builds of one version
  overwrote each other.
- **The placed binary names its own digest** — `brood-server --digest` hashes its own executable.
  It costs an exec per tunnel and a SHA-256 in the static binary, and still trusts the binary it
  asks.
- **A cache of placed containers in the client** — holds only within one process, so every CLI
  command downloads again, and a container whose binary changed meanwhile is missed.
- **A Dev Container Feature `brood-server`** — edits a Definition Brood does not own, and the lock
  pins one version for every client. An unlocked Feature breaks
  [NUC-container-hides-host-daemon §3](NUC-container-hides-host-daemon.md).
- **Download inside the container from a release** — needs network access and a trust anchor in
  the container, and fails offline.
- **A sidecar container** — a second container per Workspace that shares its namespaces. It needs
  privileges the Workspace does not grant, and doubles what the engine manages.

## Sources / Prior art

- Docker Engine API, *Extract an archive of files or folders to a directory in a container* —
  <https://docs.docker.com/reference/api/engine/version/v1.47/#tag/Container/operation/PutContainerArchive>.
- Docker Engine API, *Get information about files in a container* (the `HEAD` of an archive) —
  <https://docs.docker.com/reference/api/engine/version/v1.47/#tag/Container/operation/ContainerArchiveInfo>.
- Content-addressed paths, as Nix lays out its store —
  <https://nix.dev/manual/nix/2.24/store/store-path>.
- VS Code Remote, the server it installs into a container on connect —
  <https://code.visualstudio.com/docs/devcontainers/containers#_system-requirements>.
- VS Code Remote, whose server folder in a container names the commit of its build —
  <https://code.visualstudio.com/docs/remote/troubleshooting#_cleaning-up-the-vs-code-server-on-the-remote>.
- Dev Container Features — <https://containers.dev/implementors/features/>.

## Consequences

- Positive: any running Dev Container works without a change to its Definition, and the server
  always matches the client.
- Positive: a tunnel to a container with its binary in place costs one stat, no download. Two
  builds of one version, as in development, lie apart and never overwrite each other.
- Negative / trade-offs:
  - A binary truncated to the right size at the right path would be reused. The upload writes it
    whole through the engine's archive, and the host's lock keeps two clients from writing at
    once.
  - The first connect pays one upload, which Q-2 has to absorb.
  - Each build leaves a folder under `/opt/brood/` until something removes it.
- Follow-ups: removing the folders of old builds, which G-20 asks for and this decision leaves
  open.

## Enforcement

The unit tests of the placement in `crates/brood-core/src/place.rs` check four things:

- the path of clause 2;
- no upload and no download where the stat reports the size;
- an upload where the stat finds nothing or another size;
- a download where the stat fails.

The integration test of `brood ping`, `crates/brood-cli/tests/exec_tunnel.rs`, places the server
into a container whose Definition carries no Brood Feature and finds the binary at that path.
Each cites this ADR with a `Verifies:` marker.
