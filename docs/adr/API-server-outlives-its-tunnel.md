# API-server-outlives-its-tunnel: The Brood Server runs as long as its Workspace, and each Exec Tunnel reaches it through a relay on a Unix socket

- **Status:** ⚪ superseded by [API-server-relay-and-stop-byte](API-server-relay-and-stop-byte.md)
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`
- **Supersedes:** [API-grpc-over-exec-tunnel](API-grpc-over-exec-tunnel.md)

## Context

Today the Brood Server lives as long as the exec that started it
([API-grpc-over-exec-tunnel](API-grpc-over-exec-tunnel.md)). When `brood` ends, or its tunnel
breaks, the server exits and every terminal and process it started gets `SIGHUP`. A Claude Code
session at work on a ticket dies with the laptop's lid.

The maintainers want the opposite (G-14, G-15): the user stops `brood`, the Workspace and all its
terminals and processes keep running, and a later `brood` attaches to them again without losing
anything. Something in the Workspace has to hold them while no client is there. That something
has to be found again by the next client, which reaches the Workspace only through a new exec.

Forces:

- **Q-1 and Q-5.** No port, no socket of the host, no daemon of the host in reach. The new
  rendezvous has to stay inside the container.
- **SEC-brood-places-its-server.** The binary is placed at run time under its version. A server
  that outlives its client can be older than the next client.
- **G-2.** A version mismatch is named before any other call.
- **How an exec ends.** A process forked from an exec's session can receive `SIGHUP` when that
  exec's terminal closes. A process that the engine starts as a detached exec of its own is not
  tied to any client's exec. Podman keeps a record of each exec session by its process id, which
  the tracer bullet has to observe on both engines.

The specification's Q-5 changes in the same plan: it allows the one Unix socket of this decision
and still forbids every network port.

## Decision

We will keep one Brood Server per Workspace running and reach it through a relay on a Unix socket.

1. **Server process.** `brood-core` must start the Brood Server by a detached exec as the remote
   user, with the remote environment, when no Brood Server answers on its socket. The Brood
   Server must keep running when a client goes. It ends only when the container stops, or by
   clause 9.
2. **Socket.** The Brood Server must listen on exactly one Unix socket, `server.sock`, in the
   directory `/run/brood/<uid>/`.
   - `brood-core` must place `/run/brood/` with the Brood Server, owned by root, with the mode
     `1777`, as `/tmp` has it.
   - The Brood Server must create `/run/brood/<uid>/` with the mode `0700` where it is missing.
   - The Brood Server must refuse to listen when that directory is a symbolic link, or has another
     owner or another mode. Another user may have made it in `/run/brood/` to reach the socket.
   - Two clients that start the server at once must end with one server. The Brood Server must
     take an exclusive lock in that directory before it listens.
3. **No port, no host socket.** The Brood Server must not listen on a network port. No Workspace
   may receive a socket of the host for Brood's sake.
4. **Relay.** Each Exec Tunnel must run the placed binary as a relay.
   - The relay must join its standard input and output to one connection on the socket.
   - The relay must carry bytes only. It must not read or answer a call.
   - The relay must exit when either side closes.
5. **Transport.** Each Exec Tunnel carries one HTTP/2 connection of gRPC. The Brood Server must
   serve several such connections at once. It must write its logs to standard error, which the
   detached exec discards, and to no file.
6. **Library.** The services must be defined in Protocol Buffers in `brood-proto` and implemented
   with `tonic`.
7. **Handshake.** The first call on each new Exec Tunnel must be `Hello`. The server answers with
   its protocol version, its own version, its operating system, its user, its process id, and the
   number of Sessions it holds.
8. **Mismatch.** When the protocol version differs from the client's, the client must close the
   tunnel before any other call. Its error must name both versions, the number of Sessions the
   running server holds, and the command that restarts it.
9. **Restart.** Only a user's explicit command may replace a running Brood Server.
   - `brood-core` must end the old server, which ends its Sessions, and start the placed one by
     clause 1.
   - `brood` must name the Sessions it ends before it ends them.
10. **Protocol version.** The protocol version is one integer in `brood-proto`. A change must
    raise it when it breaks a call an older peer makes.

**Out of scope:**

- what a Session is, and how a client attaches to it and detaches from it, which
  [API-sessions-outlive-their-client](API-sessions-outlive-their-client.md) decides;
- reconnecting a dropped tunnel by itself, without the user's command;
- a Brood Server for a user other than the remote user;
- removing binaries of old versions from `/opt/brood/`.

## Latitude

None.

## Alternatives considered

- **The server of API-grpc-over-exec-tunnel, unchanged** — ends with its client and takes every
  terminal and process with it, which G-14 rules out.
- **tmux, dtach, or abduco in the Workspace** — holds terminals across clients, but adds a
  runtime dependency to every image (Q-5). It holds no process without a terminal, no exit
  status, and no output of a headless run.
- **A relay that forks the server with `setsid`** — the fork belongs to the client's exec. Reports
  show such a child killed by `SIGHUP` when the exec's terminal closes, while a detached exec
  survives.
- **An abstract Unix socket** — has no file, so no owner and no mode guard it. Every process in
  the container's network namespace may connect, whatever its user.
- **A TCP port on the container's loopback** — a network port, which Q-5 rules out, and reachable
  by every user in the container.
- **Sessions held by `brood` on the host** — end when `brood` ends, which is the case to solve.
- **A host daemon of Brood** — keeps forwards and tunnels across a closed CLI. It is a second
  process on the host that the user did not ask for. The Workspace holds the state already.
- **One Brood Server per version, side by side** — the new client would start a new server and
  leave the old one's Sessions out of sight, which G-15 rules out.

## Sources / Prior art

- Docker Engine API, *Create an exec instance* and *Start an exec instance* with `Detach` —
  <https://docs.docker.com/reference/api/engine/version/v1.47/#tag/Exec/operation/ExecStart>.
- `docker container exec`, the option `--detach` —
  <https://docs.docker.com/reference/cli/docker/exec/>.
- `podman exec`, the option `--detach` —
  <https://docs.podman.io/en/v5.6.2/markdown/podman-exec.1.html>.
- Podman issue 10320, exec sessions kept by their process id —
  <https://github.com/containers/podman/issues/10320>.
- NemoClaw issue 1175, a `setsid` child killed by `SIGHUP` where `docker exec -d` survived —
  <https://gh.r-mj.com/NVIDIA/NemoClaw/issues/1175>.
- unix(7), the permission to connect to a socket file, and abstract sockets —
  <https://man7.org/linux/man-pages/man7/unix.7.html>.
- VS Code Remote, whose server stays in the container across reconnects —
  <https://code.visualstudio.com/docs/remote/troubleshooting#_cleaning-up-the-vs-code-server-on-the-remote>.
- tmux and dtach, which keep terminals across clients by a server on a Unix socket —
  <https://github.com/tmux/tmux/wiki>, <https://dtach.sourceforge.net/>.

## Consequences

- Positive: terminals and processes survive the client, and a later client finds them. Several
  tunnels reach one server at once, so the CLI and the UI share it.
- Negative / trade-offs:
  - One more process lives in each Workspace for as long as it runs.
  - Any process of the remote user in the Workspace may connect to the socket. It gains no power
    it lacks: it runs as that user already, and Claude Code there may ptrace the same processes.
  - The running server may be older than the client until the user restarts it. A protocol
    change now asks the user to choose between the Sessions and the upgrade.
  - Podman records the detached exec as a session of the container for as long as it runs.
  - Q-5's measure changes from "no listening socket" to "one Unix socket, no network port".
  - `brood-core` knows the remote user by name only, so the server makes its own directory. A
    directory open to every user is the price, as with `/tmp`; the check of clause 2 guards it.
- Follow-ups: keeping Sessions across a protocol change; a server for another user; forwards that
  outlive `brood` on the host.

## Enforcement

An integration test opens two Exec Tunnels one after the other to a real container. It checks
that both reach the same server process by the process id of `Hello`. The test finds no TCP
listener in the container. It finds one Unix listener, at the path of clause 2, with its
directory's owner and mode. A second test starts a server that reports another protocol version.
It checks the error of clause 8 and the restart of clause 9. Tests of `brood-server` refuse a
socket directory with a foreign mode, a foreign owner, or a symbolic link. Each cites this ADR
with a `Verifies:` marker.
