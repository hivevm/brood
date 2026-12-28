# SEC-host-ports-allowed-per-start: A Workspace reaches a port of the host's loopback that its Definition or the user names, a Git URL's as its start allows by the CLI or the web UI, and never the container engine's

- **Status:** 🟢 accepted
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-core/`, `crates/brood-cli/`, the commands `brood up` and `brood forward`, the start endpoints of the API, the start form and the button *Start* of the web UI

## Context

A test in a Workspace may drive a program on the host, such as a Chrome measured through its
DevTools port on the host's `127.0.0.1`. The container does not reach that address. G-27 asks that
a process in the Workspace reach a port of the host's loopback, which a local folder's Definition
or the user names, at the same port of the container's loopback, through the Exec Tunnel. On
2026-12-07 the maintainer chose a reverse forward through the tunnel, named in the Definition and
on the command line, for the ports named alone.

Q-1 asks that Brood give no Workspace a way to the host's container engine, and that no host port
Brood forwards answer as its API. A mounted socket is one way. A host port is another: Docker
listens on TCP where its user asks, conventionally on port 2375 without TLS, and Podman's
`podman system service tcp:127.0.0.1:<port>` does the same. Such an engine answers anybody who
reaches the port, with the power to start a privileged container on the host. `hostPorts` or
`--host-port` can name that port. A Definition of a local folder is trusted to name ports, but a
mistake or a copied Definition can name the engine's, and a Git URL's names it once the user
allowed its host ports. The engine can also start on a named port after the Workspace reaches it.
The maintainer chose on 2026-12-08 to refuse such a port (clause 6).

The web UI asks for each other permission of a Git URL that the CLI knows:

- the host command ([SEC-lifecycle-and-host-commands §4](SEC-lifecycle-and-host-commands.md));
- host paths and variables
  ([SEC-host-access-asked-each-start §6](SEC-host-access-asked-each-start.md));
- the exposure of an `appPort` on a host address
  ([API-daemon-exposes-app-ports §15](API-daemon-exposes-app-ports.md)).

The architecture review of 2026-12-25 found that the web UI could not allow a Git URL's host ports,
a copy missed when the steps before a start were written twice. On 2026-12-25 the maintainer chose
to let the web UI allow them, in the form of the exposure:

- the API's start options carry `allowHostPorts`, a bool, all or none, as the CLI's flag;
- the refusal of a start names the ports;
- the page shows them with one button that allows them and starts again.

On 2026-12-26 the maintainer chose to refuse a new Git URL's container whose Definition names host
ports the start does not allow, in the CLI and the API alike. Host paths and the host command of a
Git URL are refused that way already. An existing container of a Git URL without the label starts
as before, whatever its Definition names now, and says so. No permission at its start could give
it the ports, which only a new container gets.

Forces:

- **The way without Brood.** `socat` on the host, bound to the Docker bridge, and a container
  that dials `host.docker.internal`. Chrome refuses a request whose `Host` is not `localhost`, so
  a client in the container resolves the host's name first. Rootless Podman has no Docker bridge
  to bind.
- **The other direction exists.** The brood daemon serves a port of the container on the host's
  loopback, through the Exec Tunnel
  ([API-daemon-exposes-app-ports](API-daemon-exposes-app-ports.md)). For a forward, the Brood
  Server dials inside the container and listens on no port.
- **Trust.** A port on the host's loopback is meant for the host alone. A Definition from a Git URL
  is code nobody on the host has read
  ([SEC-logins-host-or-none-chosen](SEC-logins-host-or-none-chosen.md)), and the specification
  forbids opening a port of the host because such a Definition asks for it, without the user's
  instruction. A click on the page's button is such an instruction, as the CLI's flag is.
- **A permission at each start.**
  [SEC-host-access-asked-each-start](SEC-host-access-asked-each-start.md) asks a permission at
  each start, so *Start* of an existing container whose label holds ports asks too. The probe
  against the engine holds whoever allowed the port.
- **A container keeps its labels.** A start that allows fewer ports, such as one without
  `--allow-host-ports`, would leave the Workspace reaching a port the user no longer allows. The
  maintainer chose on 2026-12-08 to refuse such a start.
- **The engine's answer.** Docker and Podman both answer `GET /_ping` with the status `200`, the
  body `OK`, and a header `Api-Version`. An ordinary server answers that path with a status of
  its own, and without that header.

## Decision

We will let a Workspace reach a port of the host's loopback that its Definition or the user
names, and never the container engine's. A Git URL's start allows its ports through the CLI or
the API.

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
   - A Git URL's hold only where its start allows them. `brood up --allow-host-ports` allows
     them, and so does `allowHostPorts` in the start options of the API.
   - The permission covers each port of the Definition, or none.
   - Brood must not store the permission. The user gives it at each start.
   - `brood up` and the API record the ports that hold in the container's label
     `brood.host-ports`, which the daemon reads. A container keeps the label it was created with.
   - Brood must refuse a start of an existing container whose label `brood.host-ports` holds a
     port that this start does not allow. The refusal names each such port, and how the container
     is created anew. For a Git URL, it names `--allow-host-ports` too.
   - The API must answer such a refusal with the ports as a list `hostPorts` where
     `allowHostPorts` lifts it. That is a Git URL's start whose Definition still names each such
     port.
   - Brood must refuse a start of a new Git URL's container whose Definition names `hostPorts`
     where this start does not allow them. It refuses before it pulls, builds, or creates
     anything. The refusal names each such port and `--allow-host-ports`. This holds for the CLI
     and the API alike. The API must answer it with the ports as a list `hostPorts`.
   - Brood must start an existing container of a Git URL without the label `brood.host-ports`,
     whatever its Definition names now. The phase `not-applied` names the ports it does not reach.
5. **In the web UI.**
   - The web UI must show the ports of a refusal for host ports.
   - It must offer one button beside them.
   - The button starts again with `allowHostPorts`, for that start alone.
   - This holds for a start of a new Git URL and for *Start* of an existing container.
6. **The engine refused.** The holder must not join a connection to a port where the container
   engine answers. This holds whoever named or allowed the port.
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
7. **Showing.** `brood forward`, `brood daemon status`, and the web UI show each such port beside
   the forwards. They name the error that keeps one closed, such as a port taken in the container.

**Out of scope:**

- an address of the host other than its loopback, and a host port at another number in the
  container;
- UDP;
- an engine that answers only over TLS;
- a permission for some of a Definition's ports and not others.

## Latitude

None.

## Alternatives considered

- **The CLI's flag alone, and a new container started without its host ports** — an earlier decision
  held this one's clauses but the web UI's, with a narrower clause 4. That clause lacked the
  permission for all ports or none, and that the permission is not stored. It also lacked the
  refusal of a new container, the API's list `hostPorts`, and the start of a container without the
  label. A Git URL's ports held only where `brood up` was given `--allow-host-ports`, and the API's
  start options had no such field. A new Git URL's container without the flag started without the
  ports and named it, and the refusal of an existing container named `brood rm` alone. It did not
  stand. The web UI asks for every other permission of a Git URL, and could not start a Git URL
  whose Definition names host ports, nor an existing container whose label holds them. A permission
  given later held only after `brood rm`, and the page had no refusal to answer with its button. A
  user of the page would have to leave it for one start.
- **Refuse only a start through the API** — the CLI and the UI would differ in a step before the
  start, which is how the UI came to lack host ports.
- **A checkbox per port** — the CLI allows all or none, and two forms of the same permission
  would differ in what one start can allow.
- **Keep the permission on the container or in the settings** — against
  [SEC-host-access-asked-each-start §7](SEC-host-access-asked-each-start.md), which asks at each
  start.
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

- The web UI's buttons for the exposure and the host command, and its checkboxes for host paths
  and variables, in `crates/brood-api/web/app.js`, read on 2026-12-26.
- The architecture review of 2026-12-25, which found the web UI without host ports.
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

- Positive: a user of the web UI starts a Git URL with host ports, and its existing container,
  without leaving the page. The CLI and the UI ask for the same permission, in the same form.
- Positive: a test in a Workspace reaches a browser or service on the host under every engine,
  without a tool on the host, and as `localhost`.
- Positive: a named port where the engine answers plain HTTP is refused, at `Listen` and on each
  connection, which serves Q-1. Q-1 asks what the probe decides: an engine that answers only over
  TLS is outside it.
- Positive: a Workspace never reaches a host port that its latest start does not allow.
- Negative / trade-offs: `brood up` of a Git URL whose Definition names host ports fails without
  `--allow-host-ports`, where it started without the ports before. A user who wants none of them
  edits the Definition.
- Negative / trade-offs: `brood rebuild` of such a Git URL fails without `--allow-host-ports` too.
- Negative / trade-offs: one click allows every port the Definition names. A user who wants
  fewer edits the Definition, as with the CLI.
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
  `crates/brood-server/src/forward.rs`, `crates/brood-client/src/forward.rs`,
  `crates/brood-client/tests/forward.rs`) join a connection in the container to a listener of the
  test's own. They close it where the host refuses, and free the port when `Listen` ends. Tests of
  `brood-server` find `WatchPorts` passing its own listeners by, also while a `Listen` binds.
- A test of `brood-client` (`crates/brood-client/tests/forward.rs`) runs a fake engine on a port
  of the host's loopback. It finds the port refused by name at `Listen`. It finds a connection
  refused and closed where the engine starts after `Listen`. It finds an ordinary server joined.
- A test of `brood-api` (`crates/brood-api/tests/api.rs`) finds the holder showing the ports the
  label names beside the forwards.
- Tests of `brood-api` (`crates/brood-api/tests/api.rs`) find a Git URL's start refused with the
  list `hostPorts`, and the same start with `allowHostPorts` started. They find the holder holding
  the collector's port as a host port. Where a host port's `Listen` failed, they find the
  Workspace's own port at that number forwarded.
- Tests of the page (`crates/brood-api/tests/page/`) find the ports of such a refusal shown. They
  find the one button starting again with `allowHostPorts`. They do so for a new Git URL and for
  *Start* of an existing container.
- Tests of `brood-devcontainer` (`crates/brood-devcontainer/src/brood.rs`) read `hostPorts` and
  refuse another value.
- Tests of `brood-core` (`crates/brood-core/src/workspace.rs`) record the label for a local
  folder and leave a Git URL's out unless allowed.
  - They find a new Git URL's container refused before any call that creates it, where the
    Definition names host ports the start does not allow. The refusal names the ports and
    `--allow-host-ports`.
  - They find a start of an existing container refused where the label holds a port the start
    does not allow. The refusal names the ports and how to create the container anew.
  - They find a trusted source's entry giving no host port, and a label of the image speaking
    for no choice of the user.
- A test of `brood-core` (`crates/brood-core/src/rebuild.rs`) finds a Git URL's rebuild reaching
  host ports only with their permission.
