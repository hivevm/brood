# SEC-old-servers-pruned-as-root: Brood removes the folders of old Brood Servers as root, past a grace and only where no process runs from them

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/src/place.rs`, `crates/brood-server/`, every command that places or starts a Brood Server

## Context

Brood places each build of the Brood Server in a folder of its own,
`/opt/brood/<version>-<digest>/`
([SEC-server-placed-by-digest §2](SEC-server-placed-by-digest.md)). Each new build of `brood` that
reaches a container leaves one more folder there. G-20 asks that the folders no running Brood
Server uses, and that arrived more than ten minutes before, go once Brood places or starts a
server. The ADR that places the server leaves that removal out of scope; no ADR decided it.

The engine's archive API uploads the binary as root, so the folders belong to root. The Brood
Server runs as the remote user
([API-server-relay-and-listen-ports §1](API-server-relay-and-listen-ports.md)) and cannot remove
them. The container may have no shell and no `rm`: the Brood Server runs in a `scratch`-based image
(Q-5).

Two clients on one host, such as the CLI and the web UI, may place a build one after the other.
One may have placed a binary that its relay has not started yet. A folder whose binary a process
still runs must stay, or that process loses its program.

## Decision

We will remove the folders of old Brood Servers by `brood-server prune`, run as root in the
container.

1. **When.** After the Exec Tunnel connects, `brood-core` runs the prune where it uploaded the
   binary or started a server. A reuse of a running server's binary runs none.
2. **Who.** `brood-core` runs `<placed binary> prune` through the Backend, as `root`.
3. **What.** The prune removes a folder directly under `/opt/brood/` only where all hold:
   - its name has the form `<version>-<16 hex digits>`;
   - it is not the folder of the binary that prunes;
   - no process runs from it, as `/proc/<pid>/exe` or the first argument of
     `/proc/<pid>/cmdline` names;
   - neither the folder nor its binary changed within the grace, by their change time.

   A folder of another name, and any file, stays.
4. **Grace.** The grace is ten minutes. `brood-server prune --grace <seconds>` sets another,
   which only a test passes.
5. **Failure.** A prune that fails ends no start and no tunnel. `brood` names its reason on
   standard error. The prune names each folder it removed on its own standard error.

**Out of scope:**

- the folders in a container Brood no longer starts;
- the images that Brood derives, and the clones;
- an owner of `/opt/brood` other than root.

## Latitude

None.

## Alternatives considered

- **Keep every folder** — the folders of old builds pile up in each long-lived container, one per
  build of `brood` that reached it, against G-20.
- **Remove from the host by an exec of `rm`** — needs a shell and `rm` in the container, which a
  `scratch`-based image does not have (Q-5), and the host cannot see which processes run.
- **Let the Brood Server prune as its own user** — it runs as the remote user and cannot remove
  folders that belong to root.
- **Remove at once, without a grace** — a binary that another client placed and has not started
  yet would go before it runs.

## Sources / Prior art

- proc(5), `/proc/<pid>/exe` and `/proc/<pid>/cmdline` —
  <https://man7.org/linux/man-pages/man5/proc.5.html>.
- inode(7), the change time `st_ctime`, which an upload sets and no archive sets back —
  <https://man7.org/linux/man-pages/man7/inode.7.html>.

## Consequences

- Positive: a long-lived container keeps one folder per build in use, and those of the last ten
  minutes (G-20).
- Positive: the prune needs nothing in the container but the binary Brood placed (Q-5).
- Negative / trade-offs: an exec as root runs in every Workspace whose server Brood places or
  starts. It runs Brood's own binary, which Brood placed by its digest.
- Negative / trade-offs: where the engine refuses root, as a rootless engine may for an image's
  root, the folders stay and `brood` names why.
- Follow-ups: whether the derived images of removed Workspaces are removed too.

## Enforcement

The unit test `prune_removes_the_placed_folders_no_process_runs_from` in
`crates/brood-server/src/daemon.rs` removes an old placed folder (clause 3). It keeps the own one,
one a process runs from, a young one, and one of another name. The unit test
`a_prune_that_fails_fails_no_tunnel_and_a_placed_running_server_prunes_nothing` in
`crates/brood-core/src/place.rs` covers clauses 1 and 5. A failing prune fails no tunnel there,
and the reuse of a running server's binary prunes nothing. That the prune runs as root
(clause 2) is read in review. The integration test
`a_started_server_prunes_an_old_folder_past_its_grace_and_keeps_its_own` in
`crates/brood-cli/tests/exec_tunnel.rs` prunes in a container. Each cites this ADR with a
`Verifies:` marker.
