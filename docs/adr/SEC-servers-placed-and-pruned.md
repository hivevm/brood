# SEC-servers-placed-and-pruned: Brood places the Brood Server itself, at a path that names its version and digest, and removes the old ones as root

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-server/`, the Definition of every Workspace Brood starts, every command that places or starts a Brood Server
- **Extends:** NUC-container-hides-host-daemon §3

## Context

Every Workspace needs a Brood Server whose version matches the client (G-1, G-2). The
specification's *Threats & Forbidden Actions* forbid placing a Brood Server binary that does not
match the version of the client that placed it. G-9 asks the same for a Dev Container without NUC,
whose Definition Brood does not own.

Two ways bring a binary into a Dev Container:

- A Dev Container Feature installs it at build time. A NUC project locks each Feature by its major
  tag ([NUC-container-hides-host-daemon §3](NUC-container-hides-host-daemon.md)). A Brood Feature
  would edit the project's Definition and its lock, and the lock pins one version for every client
  that opens the container.
- Brood places it at run time, by an upload through the engine's API. The Definition stays as it is,
  and the version always matches the client.

The Brood Server outlives its tunnel
([API-server-relay-and-listen-ports](API-server-relay-and-listen-ports.md)), and a tunnel opens for
each command and for each poll of the UI's list of Sessions. A check for the placed binary therefore
runs every few seconds. The engine's API tells the size of a path by a stat, but no digest. A
comparison of digests would download the whole binary, several MB, on each tunnel. A binary whose
path names the digest of the client's binary is that binary, so one stat answers what a download
would. Q-2 bounds `brood ping`, the first upload included, at 2 seconds.

Each new build of `brood` that reaches a container leaves one more such folder there. G-20 asks that
the folders no running Brood Server uses, and that arrived more than ten minutes before, go once
Brood places or starts a server.

The engine's archive API uploads the binary as root, so the folders belong to root. The Brood Server
runs as the remote user
([API-server-relay-and-listen-ports §1](API-server-relay-and-listen-ports.md)) and cannot remove
them. The container may have no shell and no `rm`: the Brood Server runs in a `scratch`-based image
(Q-5).

Two clients on one host, such as the CLI and the web UI, may place a build one after the other. One
may have placed a binary that its relay has not started yet. A folder whose binary a process still
runs must stay, or that process loses its program.

## Decision

We will place the Brood Server at run time, at a path that names its version and digest. We will
remove the folders of old ones by `brood-server prune`, run as root in the container.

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
7. **When pruned.** After the Exec Tunnel connects, `brood-core` runs the prune where it uploaded
   the binary or started a server. A reuse of a running server's binary runs none.
8. **Who prunes.** `brood-core` runs `<placed binary> prune` through the Backend, as `root`.
9. **What goes.** The prune removes a folder directly under `/opt/brood/` only where all hold:
   - its name has the form `<version>-<16 hex digits>`;
   - it is not the folder of the binary that prunes;
   - no process runs from it, as `/proc/<pid>/exe` or the first argument of `/proc/<pid>/cmdline`
     names;
   - neither the folder nor its binary changed within the grace, by their change time.

   A folder of another name, and any file, stays.
10. **Grace.** The grace is ten minutes. `brood-server prune --grace <seconds>` sets another, which
    only a test passes.
11. **A prune that fails.** It ends no start and no tunnel. `brood` names its reason on standard
    error. The prune names each folder it removed on its own standard error.

**Out of scope:**

- where the client finds the binaries it carries, which
  [OPS-server-built-static-beside-brood](OPS-server-built-static-beside-brood.md) decides;
- an owner of `/opt/brood` other than root;
- the folders in a container Brood no longer starts;
- the images that Brood derives, and the clones.

## Latitude

None.

## Alternatives considered

- **A path that names the version alone, reuse by size and digest** — an earlier decision placed the
  binary at `/opt/brood/<version>/brood-server`, by an upload or a read-only mount, and reused it
  where its size and SHA-256 matched the client's. It did not stand: the engine tells no digest, so
  every tunnel downloaded the placed binary to compare it. Two builds of one version overwrote each
  other.
- **The placed binary names its own digest** — `brood-server --digest` hashes its own executable. It
  costs an exec per tunnel and a SHA-256 in the static binary, and still trusts the binary it asks.
- **A cache of placed containers in the client** — holds only within one process, so every CLI
  command downloads again, and a container whose binary changed meanwhile is missed.
- **A Dev Container Feature `brood-server`** — edits a Definition Brood does not own, and the lock
  pins one version for every client. An unlocked Feature breaks
  [NUC-container-hides-host-daemon §3](NUC-container-hides-host-daemon.md).
- **Download inside the container from a release** — needs network access and a trust anchor in the
  container, and fails offline.
- **A sidecar container** — a second container per Workspace that shares its namespaces. It needs
  privileges the Workspace does not grant, and doubles what the engine manages.
- **Keep every folder** — the folders of old builds pile up in each long-lived container, one per
  build of `brood` that reached it, against G-20.
- **Remove from the host by an exec of `rm`** — needs a shell and `rm` in the container, which a
  `scratch`-based image does not have (Q-5), and the host cannot see which processes run.
- **Let the Brood Server prune as its own user** — it runs as the remote user and cannot remove
  folders that belong to root.
- **Remove at once, without a grace** — a binary that another client placed and has not started yet
  would go before it runs.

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
- proc(5), `/proc/<pid>/exe` and `/proc/<pid>/cmdline` —
  <https://man7.org/linux/man-pages/man5/proc.5.html>.
- inode(7), the change time `st_ctime`, which an upload sets and no archive sets back —
  <https://man7.org/linux/man-pages/man7/inode.7.html>.

## Consequences

- Positive: any running Dev Container works without a change to its Definition, and the server
  always matches the client.
- Positive: a tunnel to a container with its binary in place costs one stat, no download. Two builds
  of one version, as in development, lie apart and never overwrite each other.
- Positive: a long-lived container keeps one folder per build in use, and those of the last ten
  minutes (G-20).
- Positive: the prune needs nothing in the container but the binary Brood placed (Q-5).
- Negative / trade-offs:
  - A binary truncated to the right size at the right path would be reused. The upload writes it
    whole through the engine's archive, and the host's lock keeps two clients from writing at once.
  - The first connect pays one upload, which Q-2 has to absorb.
- Negative / trade-offs: an exec as root runs in every Workspace whose server Brood places or
  starts. It runs Brood's own binary, which Brood placed by its digest.
- Negative / trade-offs: where the engine refuses root, as a rootless engine may for an image's
  root, the folders stay and `brood` names why.
- Follow-ups: whether the derived images of removed Workspaces are removed too.

## Enforcement

The unit tests of the placement in `crates/brood-core/src/place.rs` check four things:

- the path of clause 2;
- no upload and no download where the stat reports the size;
- an upload where the stat finds nothing or another size;
- a download where the stat fails.

The integration test of `brood ping`, `crates/brood-cli/tests/exec_tunnel.rs`, places the server
into a container whose Definition carries no Brood Feature and finds the binary at that path. Each
cites this ADR with a `Verifies:` marker.

The unit test `prune_removes_the_placed_folders_no_process_runs_from` in
`crates/brood-server/src/daemon.rs` removes an old placed folder (clause 9). It keeps the own one,
one a process runs from, a young one, and one of another name. The unit test
`a_prune_that_fails_fails_no_tunnel_and_a_placed_running_server_prunes_nothing` in
`crates/brood-core/src/place.rs` covers clauses 7 and 11. A failing prune fails no tunnel there, and
the reuse of a running server's binary prunes nothing. That the prune runs as root (clause 8) is
read in review. The integration test
`a_started_server_prunes_an_old_folder_past_its_grace_and_keeps_its_own` in
`crates/brood-cli/tests/exec_tunnel.rs` prunes in a container. Each cites this ADR with a
`Verifies:` marker.
