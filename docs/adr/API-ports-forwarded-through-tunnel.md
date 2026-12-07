# API-ports-forwarded-through-tunnel: A forwarded port is served on the host's loopback and carried through the Exec Tunnel by a call of its own

- **Status:** ⚪ superseded by [API-ports-found-and-forwarded](API-ports-found-and-forwarded.md)
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood forward` and `brood serve`

## Context

A definition lists in `forwardPorts` the ports of servers in the container that the user opens on
the host, such as a web server on port 8000 (user story 6 of the spec nuc-definitions). VS Code
serves each on the host's `localhost` and carries its connections into the container.

The Brood Server listens on no port and no socket, and every byte between host and container goes
through the Exec Tunnel
([API-grpc-over-exec-tunnel §1, §2](API-grpc-over-exec-tunnel.md)). gRPC carries many streams on
the tunnel's one HTTP/2 connection. A host port opened by Brood is open while a process of Brood
holds it; `brood up` ends once the Workspace runs, and `brood serve` runs until it is stopped
([API-ui-through-local-http-api](API-ui-through-local-http-api.md)).

## Decision

We will serve each forwarded port on the host's `127.0.0.1`, and carry each connection through
the Exec Tunnel as a call `Connect`.

1. **Subset.** `forwardPorts` joins the subset of
   [API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md),
   as a list of port numbers from 1 to 65535. A string such as `"db:5432"` must be refused by
   name. `portsAttributes` and `otherPortsAttributes` stay refused.
2. **Record.** The label `devcontainer.metadata` of the Workspace's container holds the ports as
   `forwardPorts`, so that a command on a found Workspace reads them.
3. **Call.** `Connect` is a stream both ways. The client sends the port first and once, then the
   bytes the host's connection sends, and ends its stream when that connection stops sending. The
   server answers with the bytes the container's server sends, and ends when that server closes.
   The protocol version rises to 3
   ([API-grpc-over-exec-tunnel §6](API-grpc-over-exec-tunnel.md)).
4. **Inside.** The Brood Server connects to `127.0.0.1` of the container at the port, and to
   `::1` where that is refused. It listens on no port
   ([API-grpc-over-exec-tunnel §2](API-grpc-over-exec-tunnel.md)). A refused connection ends the
   call with an error naming the port.
5. **Host.** The client listens on the host's `127.0.0.1` at the same port. A host port that is
   taken must be named in an error, and Brood forwards that port to no other host port.
6. **Holders.** `brood forward [<name>]` holds the forwards of a Workspace in the foreground,
   until it is stopped or the Workspace stops. `brood serve` holds them for each running
   Workspace while it runs. The web UI shows each forward with its host port, or the error that
   keeps it closed.
7. **End.** When the Workspace stops, its Exec Tunnel ends, and the holder closes the Workspace's
   host ports.

**Out of scope:**

- forwarding to another host than the container, as `"db:5432"` asks;
- a host port other than the container's port;
- `portsAttributes`, `otherPortsAttributes`, and ports found while the Workspace runs;
- UDP.

## Latitude

None.

## Alternatives considered

- **The engine's port publishing** (`-p 8000:8000`) — fixed when the container is created, and
  the engine opens the port on every interface where the user does not name one.
- **One Exec Tunnel per connection** — a new exec and Handshake for each connection a browser
  opens; gRPC already carries many streams on one tunnel.
- **A listening socket of the Brood Server in the container** — breaks
  [API-grpc-over-exec-tunnel §2](API-grpc-over-exec-tunnel.md).
- **Only `brood forward`** — the web UI could not show or hold a forward.
- **Only `brood serve`** — a user without the web UI would have no forward.
- **`brood up` holds the forwards** — `brood up` ends once the Workspace runs.

## Sources / Prior art

- The Dev Container JSON reference, `forwardPorts`:
  <https://containers.dev/implementors/json_reference/#general-properties>.
- gRPC streams over one HTTP/2 connection: <https://grpc.io/docs/what-is-grpc/core-concepts/>.
- `kubectl port-forward`, which carries connections through the API server in the same way:
  <https://kubernetes.io/docs/tasks/access-application-cluster/port-forward-access-application-cluster/>.

## Consequences

- Positive: a server in the Workspace opens in the host's browser, and the container gets no port
  and no socket.
- Negative / trade-offs: a forward lives only while `brood forward` or `brood serve` runs.
- Negative / trade-offs: an older Brood Server is refused by a newer `brood` until it is placed
  again, which `brood` does on its next call.
- Follow-ups: forwards to other hosts, other host ports, and the attributes of ports.

## Enforcement

An in-process test of `brood-server` and `brood-client` carries bytes both ways through
`Connect` to a local server, and names a refused port. A test of the client names a taken host
port. The integration test in the job `integration` opens a server's page in a Workspace through
`brood forward`, and finds the host port closed once the Workspace stops. Each cites this ADR
with a `Verifies:` marker.
