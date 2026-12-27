# SEC-host-ports-refuse-the-engine: A Workspace reaches a port of the host's loopback that its Definition or the user names, through its Exec Tunnel, and never the container engine's

- **Status:** ⚪ superseded by [SEC-host-ports-allowed-per-start](SEC-host-ports-allowed-per-start.md)
- **Date:** 2026-12-08
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-core/`, the commands `brood up` and `brood forward`

## Context

A test in a Workspace may drive a program on the host, such as a Chrome measured through its
DevTools port on the host's `127.0.0.1`. The container does not reach that address. G-27 asks that
a process in the Workspace reach a port of the host's loopback, which a local folder's Definition
or the user names, at the same port of the container's loopback, through the Exec Tunnel.

Q-1 asks that Brood give no Workspace a way to the host's container engine, and that no host port
Brood forwards answer as its API. A mounted socket is one way.
A host port is another: Docker listens on TCP where its user asks, conventionally on port 2375
without TLS, and Podman's `podman system service tcp:127.0.0.1:<port>` does the same. Such an
engine answers anybody who reaches the port, with the power to start a privileged container on
the host. `hostPorts` or `--host-port` can name that port. A Definition
of a local folder is trusted to name ports, but a mistake or a copied Definition can name the
engine's, and a Git URL's names it once the user allowed its host ports. The engine can also
start on a named port after the Workspace reaches it. The maintainer chose on 2026-12-08 to refuse
such a port (clause 6).

Forces:

- **The way without Brood.** `socat` on the host, bound to the Docker bridge, and a container
  that dials `host.docker.internal`. Chrome refuses a request whose `Host` is not `localhost`, so
  a client in the container resolves the host's name first. Rootless Podman has no Docker bridge
  to bind.
- **The other direction exists.** The brood daemon serves a port of the container on the host's
  loopback, through the Exec Tunnel
  ([API-forwards-held-by-one-daemon](API-forwards-held-by-one-daemon.md)). For a forward,
  the Brood Server dials inside the container and listens on no port.
- **Trust.** A port on the host's loopback is meant for the host alone. A Definition from a Git
  URL is code nobody on the host has read
  ([SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md)), and the
  specification forbids opening a port of the host because such a Definition asks for it,
  without the user's instruction.
- **The engine's answer.** Docker and Podman both answer `GET /_ping` with the status `200`, the
  body `OK`, and a header `Api-Version`. An ordinary server answers that path with a status of
  its own, and without that header.

On 2026-12-07 the maintainer chose a reverse forward through the tunnel, named in the Definition
and on the command line, for the ports named alone.

A container keeps the label it was created with. A start that allows fewer ports, such as one
without `--allow-host-ports`, would leave the Workspace reaching a port the user no longer allows.
The maintainer chose on 2026-12-08 to refuse such a start.

## Decision

We will let a Workspace reach the host's loopback at a port its Definition or the user names,
and never at the container engine's.

1. **The call.** The protocol gains `Listen`.
   - The client names a port. The Brood Server listens on that port of the container's
     `127.0.0.1` and `::1`.
   - It announces each connection it accepts by an id. The call `Accept` joins one such
     connection to the client's stream.
   - The server closes the listener and its connections when `Listen` ends.
   - `WatchPorts` passes its own listeners by, so that no holder serves them back to the host.
   - The calls break none an older client makes, so the protocol's version stays. An older
     server answers `Listen` as unimplemented, which is shown as the port's error.
2. **The host's end.** For each connection, the holder dials `127.0.0.1:<port>` of the host and
   joins both. A refused dial closes the connection in the container. No other address of the
   host is dialed.
3. **Naming.** `customizations.brood.hostPorts` of the Definition names ports, and the daemon
   holds them while the Workspace runs. `brood forward --host-port <port>`, given once or more,
   holds them while that command runs.
4. **Trust.**
   - The Definition's `hostPorts` hold for a local folder's Workspace.
   - A Git URL's hold only where `brood up` was given `--allow-host-ports`.
   - `brood up` records the ports that hold in the container's label `brood.host-ports`, which
     the daemon reads. A container keeps the label it was created with.
   - Brood must refuse a start of an existing container whose label `brood.host-ports` holds a
     port that this start does not allow. The refusal names `brood rm`, after which `brood up`
     creates the container anew.
5. **Showing.** `brood forward`, `brood daemon status`, and the web UI show each such port beside
   the forwards. They name the error that keeps one closed, such as a port taken in the container.
6. **The engine refused.** The holder must not join a connection to a port where the container
   engine answers.
   - The holder probes `127.0.0.1:<port>` of the host before it calls `Listen`.
   - The holder probes the port again before it dials each connection it accepts, so that an
     engine started later is refused too.
   - The probe sends a plain HTTP request `GET /_ping`.
   - An answer with the status `200` and a header `Api-Version` is the engine's.
   - A port that is closed, that answers otherwise, or that answers nothing within a second is
     not the engine's.
   - Where the answer is the engine's, the holder refuses the port. It ends its `Listen`, which
     closes the port's connections in the container. It names the port and the engine as the
     port's error.

**Out of scope:**

- an address of the host other than its loopback, and a host port at another number in the
  container;
- UDP;
- an engine that answers only over TLS.

## Latitude

None.

## Alternatives considered

- **Named host ports without a check for the engine** — an earlier decision reached every port a
  Definition or the user named. It did not stand: a mistake or a copied Definition could name the
  engine's port, against Q-1.
- **`socat` on the host, bound to the Docker bridge** — every container reaches it there, and
  rootless Podman has no bridge.
- **The host's network for the Workspace** — every port of the host, and none of the
  Workspace's own isolation.
- **Every port of the host's loopback** — a database or an agent's socket on the host would be
  open to code in the Workspace.
- **A list of the engine's well-known ports, 2375 and 2376** — an engine listens wherever its
  user asks, and an ordinary server may use those numbers.
- **Ask the engine Brood holds for its listening addresses** — Brood reaches one engine. Another
  on the same host, such as a rootful Docker beside a rootless Podman, stays unseen.
- **Probe only at `Listen`** — an engine started later on the port would be joined.
- **Match the header `Libpod-API-Version`** — Podman alone sends it.
- **Match the header `Docker-Experimental`** — both engines send it too, Docker as `true` or
  `false`. It names a feature flag. `Api-Version` names the API itself, and one header suffices.
- **Require the body `OK` too** — both engines send it, and it adds nothing an ordinary server
  shares with the header. A check of fewer parts misses fewer engines.
- **Refuse a port and keep its other connections** — a connection to the engine that is open
  already could drive it.

## Sources / Prior art

- OpenSSH, remote forwarding (`ssh -R`), which serves the same purpose over SSH. Carried over from
  an earlier decision and not opened again.
- Chrome DevTools Protocol, `--remote-debugging-port` and its check of `Host` —
  <https://chromedevtools.github.io/devtools-protocol/>. Carried over and not opened again.
- Moby, the handler of `/_ping`, which answers `OK` without setting a status, so Go sends `200` —
  <https://github.com/moby/moby/blob/master/daemon/server/router/system/system_routes.go>, read on
  2026-12-08.
- Moby, the middleware that sets `Api-Version`, `Server`, and `Ostype` on every answer —
  <https://github.com/moby/moby/blob/master/daemon/server/middleware/version.go>, read on
  2026-12-08.
- Moby, the middleware that sets `Docker-Experimental` to `true` or `false` on every answer —
  <https://github.com/moby/moby/blob/master/daemon/server/middleware/experimental.go>, read on
  2026-12-08.
- Podman, the compatible `/_ping`, which answers `200` with `OK` and sets
  `Docker-Experimental` —
  <https://github.com/containers/podman/blob/main/pkg/api/handlers/compat/ping.go>, read on
  2026-12-08.
- Podman, the wrapper that sets `API-Version` and `Libpod-API-Version` on every answer —
  <https://github.com/containers/podman/blob/main/pkg/api/server/handler_api.go>, read on
  2026-12-08. HTTP header names are case-insensitive (RFC 9110, section 5.1), so `API-Version`
  is `Api-Version`.
- Docker, the daemon socket option and its warning against TCP without TLS —
  <https://docs.docker.com/engine/security/protect-access/>. Not opened again for this record.

## Consequences

- Positive: a test in a Workspace reaches a browser or service on the host under every engine,
  without a tool on the host, and as `localhost`.
- Positive: a named port where the engine answers plain HTTP is refused, at `Listen` and on each
  connection, which serves Q-1. Q-1 asks what the probe decides: an engine that answers only over
  TLS is outside it.
- Positive: a Workspace never reaches a host port that its latest start does not allow.
- Negative / trade-offs: any process in the Workspace reaches the ports named, with the rights of
  whoever listens there on the host.
- Negative / trade-offs: a Workspace on the host's network reaches no port this way. Its ports are
  the host's already, and the holder names that.
- Negative / trade-offs: an engine that speaks TLS, conventionally on port 2376, answers no plain
  HTTP and is not detected. This is accepted, since such an engine requires a client
  certificate, which the Workspace does not hold.
- Negative / trade-offs: each connection waits for the probe. A server that answers at once adds
  a round trip. A server that waits silently for more input adds up to a second.
- Negative / trade-offs: the server on a named port sees a request `GET /_ping` before each
  connection, and may log it.
- Negative / trade-offs: a start that allows fewer host ports than the container's label fails
  until the user removes the container, and a `brood rm` ends its Sessions.
- Negative / trade-offs: the probe and the dial are two connections. An engine that starts between
  them is joined for that one connection.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- Tests of `brood-server` and `brood-client` (`crates/brood-server/src/ports.rs`,
  `crates/brood-client/src/forward.rs`, `crates/brood-client/tests/forward.rs`) join a connection
  in the container to a listener of the test's own. They close it where the host refuses, and
  free the port when `Listen` ends. A test of `brood-server` finds `WatchPorts` passing its own
  listener by.
- A test of `brood-client` (`crates/brood-client/tests/forward.rs`) runs a fake engine on a port
  of the host's loopback. It finds the port refused by name at `Listen`. It finds a connection
  refused and closed where the engine starts after `Listen`. It finds an ordinary server joined.
- A test of `brood-api` (`crates/brood-api/tests/api.rs`) finds the holder showing the ports the
  label names beside the forwards.
- Tests of `brood-devcontainer` (`crates/brood-devcontainer/src/brood.rs`) read `hostPorts` and
  refuse another value.
- A test of `brood-core` (`crates/brood-core/src/workspace.rs`) records the label for a local
  folder and leaves a Git URL's out unless allowed. It finds a start of an existing container
  refused, with `brood rm` named, where the label holds a port the start does not allow.
