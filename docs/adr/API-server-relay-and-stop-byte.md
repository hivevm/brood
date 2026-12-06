# API-server-relay-and-stop-byte: The Brood Server runs as long as its Workspace, a relay says whether it answers, and one byte on its socket stops it

- **Status:** 🟢 accepted
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`
- **Supersedes:** [API-server-outlives-its-tunnel](API-server-outlives-its-tunnel.md)

## Context

[API-server-outlives-its-tunnel](API-server-outlives-its-tunnel.md) keeps one Brood Server per
Workspace user running and joins each Exec Tunnel to it through a relay on a Unix socket. Two
facts of the system now go beyond its text.

- **The relay's first byte.** Its clause 4 lets the relay carry bytes only. The review of the
  first ticket found a race: every tunnel started `serve` by a detached exec before the relay. An
  upload could then race an exec, and a losing `serve` lingered. The relay now writes one byte
  first: whether a server answered. `brood-core` starts `serve` only where none did.
- **The stop.** Its clause 9 leaves open how the old server ends. `stop` sent it SIGTERM. Kiri
  refuses a signal from one exec to the process of another (`Permission denied`), which the job
  `kiri` showed. `stop` now asks on the socket with one byte, `0`, before any HTTP/2. A relay's
  connection starts with the HTTP/2 preface, `PRI`, never with it.

The design revision of 2026-12-06 records both in this ADR, so that a reader of the record
finds the wire as it is. It changes no other clause.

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
3. **No port, no host socket.** The Brood Server must not listen on a network port. No Workspace
   may receive a socket of the host for Brood's sake.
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
  [API-sessions-outlive-their-client](API-sessions-outlive-their-client.md) decides;
- reconnecting a dropped tunnel by itself, without the user's command;
- a Brood Server for a user other than the remote user;
- removing binaries of old versions from `/opt/brood/`.

## Latitude

None.

## Alternatives considered

- **API-server-outlives-its-tunnel as it stands** — its relay carries bytes only, so every
  tunnel starts `serve`. Its restart needs a signal, which Kiri refuses.
- **A gRPC call that stops the server** — a server of another protocol, the very case of a
  restart, cannot answer it.
- **A file the server watches** — the server would have to poll for it, and it reaches a server
  only once it is written by its user.
- **The engine kills the exec of `serve`** — the Docker API has no call that ends an exec; only
  the whole container stops.
- The alternatives API-server-outlives-its-tunnel weighed hold as it records them.

## Sources / Prior art

- The HTTP/2 connection preface, `PRI * HTTP/2.0` —
  <https://www.rfc-editor.org/rfc/rfc9113.html#name-http-2-connection-preface>.
- kill(2), the permission to send a signal —
  <https://man7.org/linux/man-pages/man2/kill.2.html>.
- The sources of API-server-outlives-its-tunnel.

## Consequences

- Positive:
  - A tunnel to a running server costs one exec, and only the first tunnel starts `serve`.
  - A restart works where an engine keeps execs from signalling each other.
- Negative / trade-offs:
  - The socket carries a byte of its own before HTTP/2. Any client of the socket, the relay and
    `stop`, keeps to it across versions.
  - A server of a release before this ADR knows no stop byte. `stop` reaches it by SIGTERM only,
    which fails where the engine refuses signals between execs.
- Follow-ups: none.

## Enforcement

The unit and in-process tests of `brood-core` and `brood-server` cite this ADR with a `Verifies:`
marker. They check four things:
- `serve` starts only after a `0` from the relay;
- a running server is reached without a start;
- a server that does not start is named;
- `stop` ends a server, and its Sessions with it, by the byte alone, with no signal.

The engine tests of the restart run on Docker, Podman, and Kiri.
