# SEC-server-placed-by-digest: Brood places the Brood Server itself, at a path that names its version and digest

- **Status:** 🟡 proposed
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-server/`, the definition of every Workspace Brood starts
- **Supersedes:** [SEC-brood-places-its-server](SEC-brood-places-its-server.md)
- **Extends:** NUC-container-hides-host-daemon §3

## Context

[SEC-brood-places-its-server](SEC-brood-places-its-server.md) places the Brood Server at
`/opt/brood/<version>/brood-server` and reuses a binary there only where its size and SHA-256
match the one the client carries. The engine's API tells the size of a path by a stat, but no
digest. So every tunnel downloads the whole binary, several MB, to compare it. Since
[API-server-outlives-its-tunnel](API-server-outlives-its-tunnel.md), a tunnel opens for each
command and for each poll of the UI's list of Sessions, so the download repeats every few
seconds.

The maintainers decided on 2026-12-06 that the digest goes into the path. A binary whose path
names the digest of the client's binary is that binary, so one stat answers what a download
answered.

The rest of SEC-brood-places-its-server stands: the binary comes from the client at run time, and
never through a Feature.

## Decision

We will place the Brood Server at run time, at a path that names its version and digest.

1. **Placement.** `brood-core` must place the Brood Server by uploading it through the Backend.
2. **Path.** The binary must lie at `/opt/brood/<version>-<digest>/brood-server`.
   - `<version>` is the version of the client that placed it.
   - `<digest>` is the first 16 hexadecimal digits of the SHA-256 of the binary.
3. **Reuse.** `brood-core` must reuse a binary at that path where the engine's stat of it reports
   the size of the binary the client carries. Otherwise it must upload the binary.
4. **No stat.** Where the engine answers the stat with an error, `brood-core` must download the
   placed binary and compare its bytes, as SEC-brood-places-its-server did.
5. **Definition untouched.** Brood must not add a Feature, a mount, or a lifecycle command to the
   `devcontainer.json` of a Workspace, nor edit its lock.
6. **Architecture.** `brood-core` must pick the binary for the architecture the engine reports for
   the container, and fail with a message naming it when it carries none.

**Out of scope:** where the client finds the binaries it carries; who owns `/opt/brood` in the
container; removing binaries of old versions.

## Latitude

None.

## Alternatives considered

- **SEC-brood-places-its-server as it stands** — size and digest compared by a download of the
  placed binary, on every tunnel.
- **The placed binary names its own digest** — `brood-server --digest` hashes its own executable.
  It costs an exec per tunnel and a SHA-256 in the static binary, and still trusts the binary it
  asks.
- **A cache of placed containers in the client** — holds only within one process, so every CLI
  command downloads again, and a container whose binary changed meanwhile is missed.
- **A Dev Container Feature `brood-server`** — edits a definition Brood does not own, as
  SEC-brood-places-its-server records.

## Sources / Prior art

- Docker Engine API, *Get information about files in a container* (the `HEAD` of an archive) —
  <https://docs.docker.com/reference/api/engine/version/v1.47/#tag/Container/operation/ContainerArchiveInfo>.
- Content-addressed paths, as Nix lays out its store —
  <https://nix.dev/manual/nix/2.24/store/store-path>.
- VS Code Remote, whose server folder in a container names the commit of its build —
  <https://code.visualstudio.com/docs/remote/troubleshooting#_cleaning-up-the-vs-code-server-on-the-remote>.

## Consequences

- Positive: a tunnel to a container with its binary in place costs one stat, no download. Two
  builds of one version, as in development, lie apart and never overwrite each other.
- Negative / trade-offs:
  - A binary truncated to the right size at the right path would be reused. The upload writes it
    whole through the engine's archive, and the host's lock keeps two clients from writing at
    once.
  - Each build leaves a folder under `/opt/brood/` until the container goes.
- Follow-ups: removing the folders of old builds.

## Enforcement

The unit tests of the placement check four things:
- the path of clause 2;
- no upload and no download where the stat reports the size;
- an upload where the stat finds nothing or another size;
- a download where the stat fails.

The integration test of `brood ping` finds the binary at that path. Each cites this ADR with a
`Verifies:` marker.
