# API-server-relay-and-listen-ports: The Brood Server runs as long as its Workspace, a relay says whether it answers, one byte on its socket stops it, and it listens on a port only for `Listen`

- **Status:** 🟢 accepted
- **Date:** 2026-12-08
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`
- **Supersedes:** [API-server-relay-and-stop-byte](API-server-relay-and-stop-byte.md)

## Context

The client drives terminals, files, processes, and agents in a Workspace (G-6 to G-8). One
channel always exists between host and container: an exec with attached standard streams, which
every engine with a Docker-compatible API offers. gRPC brings typed services, streaming in both
directions, and code generation for Rust through tonic and prost. It runs over any ordered byte
stream that carries HTTP/2.

This ADR restates [API-server-relay-and-stop-byte](API-server-relay-and-stop-byte.md), and carries
each of its clauses at the same number. Its clause 3 said the Brood Server listens on no network
port. Since [SEC-host-ports-reachable-from-workspace](SEC-host-ports-reachable-from-workspace.md),
the Brood Server listens on the container's loopback at each port a client's `Listen` names
([SEC-host-ports-refuse-the-engine §1](SEC-host-ports-refuse-the-engine.md)). The design revision
of 2026-12-08 found the contradiction. The maintainer chose on 2026-12-08 to allow those ports in
clause 3, and nothing else.

Forces:

- **Sessions outlive the client (G-12, G-13).** A user stops `brood`, and the Workspace's
  terminals and processes keep running. A later `brood` attaches to them again. Something in the
  Workspace holds them while no client is there, and the next client, which reaches the
  Workspace only through a new exec, finds it again.
- **Q-1 and Q-5.** No socket of the host and no daemon of the host in reach. The rendezvous
  stays inside the container: one Unix socket, in a directory only its user enters. A port of the
  container's loopback opens only while a client's `Listen` names it.
- **Placement.** Brood places the binary at run time under its version
  ([SEC-server-placed-by-digest](SEC-server-placed-by-digest.md)). A server that outlives its
  client can be older than the next client, and G-2 names a version mismatch before any other
  call.
- **How an exec ends.** A process forked from an exec's session can receive `SIGHUP` when that
  exec's terminal closes. A process the engine starts as a detached exec of its own is tied to no
  client's exec. Podman keeps a record of each exec session by its process id.
- **One start per server.** Where every tunnel started `serve` before its relay, an upload raced
  an exec, and a losing `serve` lingered. The relay therefore says first whether a server
  answered, and only a tunnel that found none starts one.
- **Signals between execs.** Kiri refuses a signal from one exec to the process of another
  (`Permission denied`). A stop therefore asks on the socket. A relay's connection starts with
  the HTTP/2 preface, `PRI`, so one byte `0` before it tells a stop apart.

## Decision

We will run one Brood Server per Workspace behind a relay, and stop it by a byte on its socket.

1. **Server process.** `brood-core` must start the Brood Server by a detached exec as the remote
   user, with the remote environment. It must do so only where the relay reports no server. The
   Brood Server must keep running when a client goes. It ends only when the container stops, or by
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
3. **Ports and host sockets.**
   - The Brood Server may listen on a network port only at a port a client's `Listen` names
     ([SEC-host-ports-refuse-the-engine §1](SEC-host-ports-refuse-the-engine.md)).
   - It must listen there only on the container's `127.0.0.1` and `::1`, and only while that
     `Listen` runs.
   - It must not listen on any other network port or address.
   - No Workspace may receive a socket of the host for Brood's sake.
4. **Relay.** Each Exec Tunnel must run the placed binary as a relay.
   - The relay must write one byte first: `1` where a server answered on the socket, `0` where
     none did.
   - After `1`, the relay must join its standard input and output to that connection, and carry
     bytes only. It must not read or answer a call.
   - With `--wait`, the relay must wait up to five seconds for a server that starts.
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
   - `brood` must name the Sessions it ends before it ends them.
   - `brood-server stop` must first send the byte `0` as the first byte of a connection on the
     socket. The Brood Server must then end its Sessions, remove its socket, and end. It must do
     the same on SIGTERM.
   - Where the lock is still held after five seconds, `stop` must send SIGTERM, then SIGKILL, to
     the process the server's file of its process id names. That process must run
     `brood-server serve`.
   - `brood-core` must then start the placed server by clause 1.
10. **Protocol version.** The protocol version is one integer in `brood-proto`. A change must
    raise it when it breaks a call an older peer makes. The bytes of clauses 4 and 9 are no call,
    and every version must keep them.

**Out of scope:**

- what a Session is, and how a client attaches to it and detaches from it, which
  [API-sessions-resume-where-stopped](API-sessions-resume-where-stopped.md) decides;
- reconnecting a dropped tunnel by itself, without the user's command;
- a Brood Server for a user other than the remote user;
- removing binaries of old versions from `/opt/brood/`.

## Latitude

None.

## Alternatives considered

- **A server on the standard streams of the exec that started it** — an earlier decision served
  gRPC on the exec's standard input and output, with no socket at all. The server ended with its
  client, and every terminal and process it started received `SIGHUP`, which G-12 rules out.
- **A relay that carries bytes only** — an earlier decision had each tunnel start `serve` before
  its relay connected. An upload raced an exec, and a losing `serve` lingered. Its restart ended
  the old server by a signal, which Kiri refuses between execs.
- **No network port at all, as API-server-relay-and-stop-byte decided** — a Workspace would
  reach no port of the host's loopback, which G-25 asks for.
- **The ports of `Listen` as an exception that only SEC-host-ports-refuse-the-engine names** —
  two ADRs in force would disagree on whether the Brood Server listens on a port.
- **A listener of `Listen` on every address of the container** — another container on its
  network would reach the host's port too.
- **A TCP port forwarded into the container for the rendezvous** — opens a port in every
  Workspace for as long as it runs, which Q-5 rules out.
- **A TCP port on the container's loopback for the rendezvous** — Q-5 allows a port there only
  while a client's `Listen` names it. Every user in the container would reach the rendezvous.
- **A Unix socket in a shared volume** — needs a mount in the Workspace's Definition, which
  [SEC-server-placed-by-digest §5](SEC-server-placed-by-digest.md) rules out.
- **An abstract Unix socket** — has no file, so no owner and no mode guard it. Every process in
  the container's network namespace may connect, whatever its user.
- **JSON-RPC over the standard streams**, as LSP does — no streaming types and no generated
  client. Terminals and file transfer need both.
- **One exec per call** — pays the exec's start for every call, which fails Q-2 for an
  interactive terminal.
- **tmux, dtach, or abduco in the Workspace** — holds terminals across clients, but adds a
  runtime dependency to every image (Q-5). It holds no process without a terminal, no exit
  status, and no output of a headless run.
- **A relay that forks the server with `setsid`** — the fork belongs to the client's exec. Reports
  show such a child killed by `SIGHUP` when the exec's terminal closes, while a detached exec
  survives.
- **Sessions held by `brood` on the host** — they end when `brood` ends, which is the case to
  solve.
- **A host daemon of Brood that holds tunnels and Sessions** — a second process on the host for
  what the Workspace holds already. The brood daemon that exists holds forwards alone
  ([API-forwards-held-by-daemon](API-forwards-held-by-daemon.md)).
- **One Brood Server per version, side by side** — the new client would start a new server and
  leave the old one's Sessions out of sight, which G-13 rules out.
- **A gRPC call that stops the server** — a server of another protocol, the very case of a
  restart, cannot answer it.
- **A file the server watches** — the server would have to poll for it, and it reaches a server
  only once its user writes it.
- **The engine kills the exec of `serve`** — the Docker API has no call that ends an exec; only
  the whole container stops.

## Sources / Prior art

- gRPC over HTTP/2 — <https://github.com/grpc/grpc/blob/master/doc/PROTOCOL-HTTP2.md>.
- tonic — <https://github.com/hyperium/tonic>, release 0.14.9 on crates.io, read on 2026-11-28.
- The HTTP/2 connection preface, `PRI * HTTP/2.0` —
  <https://www.rfc-editor.org/rfc/rfc9113.html#name-http-2-connection-preface>.
- Docker Engine API, creating and starting an exec with attached streams or with `Detach` —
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
- kill(2), the permission to send a signal —
  <https://man7.org/linux/man-pages/man2/kill.2.html>.
- VS Code Remote, whose server stays in the container across reconnects —
  <https://code.visualstudio.com/docs/remote/troubleshooting#_cleaning-up-the-vs-code-server-on-the-remote>.
- VS Code Remote and the Language Server Protocol, which run their protocols over the standard
  streams of a child process — <https://microsoft.github.io/language-server-protocol/>.
- tmux and dtach, which keep terminals across clients by a server on a Unix socket —
  <https://github.com/tmux/tmux/wiki>, <https://dtach.sourceforge.net/>.

## Consequences

- Positive:
  - Terminals and processes survive the client, and a later client finds them.
  - Several tunnels reach one server at once, so the CLI and the UI share it.
  - One channel serves every engine with a Docker-compatible API, and later Kubernetes through
    its exec.
  - A tunnel to a running server costs one exec, and only the first tunnel starts `serve`.
  - A restart works where an engine keeps execs from signalling each other.
- Negative / trade-offs:
  - One more process lives in each Workspace for as long as it runs.
  - Any process in the Workspace may connect to a port a client's `Listen` names, and reaches
    the host's port behind it. SEC-host-ports-refuse-the-engine decides which ports a client
    names.
  - Any process of the remote user in the Workspace may connect to the socket. It gains no power
    it lacks: it runs as that user already, and Claude Code there may ptrace the same processes.
  - The running server may be older than the client until the user restarts it. A protocol
    change asks the user to choose between the Sessions and the upgrade.
  - Podman records the detached exec as a session of the container for as long as it runs.
  - `brood-core` knows the remote user by name only, so the server makes its own directory. A
    directory open to every user is the price, as with `/tmp`; the check of clause 2 guards it.
  - The engine multiplexes standard output and standard error on one stream, which the client
    separates. A broken exec drops every call in flight.
  - The socket carries a byte of its own before HTTP/2. Every client of the socket, the relay and
    `stop`, keeps to it across versions.
  - A server of a release older than the stop byte knows none. `stop` reaches it by SIGTERM only,
    which fails where the engine refuses signals between execs.
- Follow-ups: keeping Sessions across a protocol change; a server for another user.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- The unit and in-process tests of `brood-core` (`crates/brood-core/src/place.rs`) and
  `brood-server` (`crates/brood-server/src/daemon.rs`, `crates/brood-server/tests/daemon.rs`)
  check four things:
  - `serve` starts only after a `0` from the relay;
  - a running server is reached without a start;
  - a server that does not start is named;
  - `stop` ends a server, and its Sessions with it, by the byte alone, with no signal.
- The unit tests of `crates/brood-server/src/daemon.rs` refuse a socket directory with a foreign
  mode, a foreign owner, or a symbolic link. `crates/brood-server/tests/daemon.rs` finds that
  connections one after the other and at once reach one server, and that a second server gives
  way.
- `crates/brood-server/tests/stdio.rs` serves gRPC on the binary's standard streams and finds no
  socket opened.
- `crates/brood-client/tests/handshake.rs` checks the Handshake and its mismatch.
- The integration tests `crates/brood-cli/tests/exec_tunnel.rs` and
  `crates/brood-cli/tests/idle_tunnel.rs` open Exec Tunnels to a real container. They check:
  - two pings reach the same server process by the process id of `Hello`;
  - two clients at once start one server;
  - without a `Listen`, the server listens on its socket alone, and on no TCP port;
  - a server of another protocol version is refused with both versions.

The engine tests of the restart run on Docker, Podman, and Kiri.

The listener of a `Listen` on the container's loopback, and its end with the call, are checked by
the tests that SEC-host-ports-refuse-the-engine names.
