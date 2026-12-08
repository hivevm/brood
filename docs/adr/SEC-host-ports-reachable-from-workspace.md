# SEC-host-ports-reachable-from-workspace: A Workspace reaches a port of the host's loopback that its Definition or the user names, through its Exec Tunnel

- **Status:** ⚪ superseded by SEC-host-ports-refuse-the-engine
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-core/`, the commands `brood up` and `brood forward`

## Context

A test in a Workspace may drive a program on the host, such as a Chrome measured through its
DevTools port on the host's `127.0.0.1`. The container does not reach that address. G-25 asks that
a process in the Workspace reach a port of the host's loopback, which a local folder's Definition
or the user names, at the same port of the container's loopback, through the Exec Tunnel.

Forces:

- **The way without Brood.** `socat` on the host, bound to the Docker bridge, and a container
  that dials `host.docker.internal`. Chrome refuses a request whose `Host` is not `localhost`, so
  a client in the container resolves the host's name first. Rootless Podman has no Docker bridge
  to bind.
- **The other direction exists.** The brood daemon serves a port of the container on the host's
  loopback, through the Exec Tunnel
  ([API-forwards-held-by-daemon](API-forwards-held-by-daemon.md)). The Brood Server dials inside
  the container and listens on no network port
  ([API-server-relay-and-stop-byte §3](API-server-relay-and-stop-byte.md)).
- **Trust.** A port on the host's loopback is meant for the host alone. A Definition from a Git
  URL is code nobody on the host has read
  ([SEC-logins-shared-with-local-sources](SEC-logins-shared-with-local-sources.md)), and the
  specification forbids opening a port of the host because such a Definition asks for it,
  without the user's instruction.

On 2026-12-07 the maintainer chose a reverse forward through the tunnel, named in the Definition
and on the command line, for the ports named alone.

## Decision

We will let a Workspace reach a port of the host's loopback that its Definition or the user
names, through its Exec Tunnel.

1. **The call.** The protocol gains `Listen`. The client names a port. The Brood Server listens on
   that port of the container's `127.0.0.1` and `::1`. It announces each connection it accepts by
   an id. The call `Accept` joins one such connection to the client's stream. The server closes
   the listener and its connections when `Listen` ends. `WatchPorts` passes its own listeners by,
   so that no holder serves them back to the host. The calls break none an older client makes,
   so the protocol's version stays. An older server answers `Listen` as unimplemented, which is
   shown as the port's error.
2. **The host's end.** For each connection, the holder dials `127.0.0.1:<port>` of the host and
   joins both. A refused dial closes the connection in the container. No other address of the
   host is dialed.
3. **Naming.** `customizations.brood.hostPorts` of the Definition names ports, and the daemon
   holds them while the Workspace runs. `brood forward --host-port <port>`, given once or more,
   holds them while that command runs.
4. **Trust.** The Definition's `hostPorts` hold for a local folder's Workspace. A Git URL's hold
   only where `brood up` was given `--allow-host-ports`. `brood up` records the ports that hold
   in the container's label `brood.host-ports`, which the daemon reads.
5. **Showing.** `brood forward`, `brood daemon status`, and the web UI show each such port beside
   the forwards. They name the error that keeps one closed, such as a port taken in the container.

**Out of scope:**

- an address of the host other than its loopback, and a host port at another number in the
  container;
- UDP.

## Latitude

None.

## Alternatives considered

- **`socat` on the host, bound to the Docker bridge** — every container reaches it there, and
  rootless Podman has no bridge.
- **The host's network for the Workspace** — every port of the host, and none of the
  Workspace's own isolation.
- **Every port of the host's loopback** — a database or an agent's socket on the host would be
  open to code in the Workspace.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- OpenSSH, remote forwarding (`ssh -R`), which serves the same purpose over SSH.
- Chrome DevTools Protocol, `--remote-debugging-port` and its check of `Host` —
  <https://chromedevtools.github.io/devtools-protocol/>.

## Consequences

- Positive: a test in a Workspace reaches a browser or service on the host under every engine,
  without a tool on the host, and as `localhost`.
- Negative / trade-offs: any process in the Workspace reaches the ports named, with the rights of
  whoever listens there on the host.
- Negative / trade-offs: a Workspace on the host's network reaches no port this way. Its ports are
  the host's already, and the holder names that.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- Tests of `brood-server` and `brood-client` (`crates/brood-server/src/ports.rs`,
  `crates/brood-client/src/forward.rs`, `crates/brood-client/tests/forward.rs`) join a connection
  in the container to a listener of the test's own. They close it where the host refuses, and
  free the port when `Listen` ends. A test of `brood-server` finds `WatchPorts` passing its own
  listener by.
- A test of `brood-api` (`crates/brood-api/tests/api.rs`) finds the holder showing the ports the
  label names beside the forwards.
- Tests of `brood-devcontainer` (`crates/brood-devcontainer/src/brood.rs`) read `hostPorts` and
  refuse another value.
- A test of `brood-core` (`crates/brood-core/src/workspace.rs`) records the label for a local
  folder and leaves a Git URL's out unless allowed.
