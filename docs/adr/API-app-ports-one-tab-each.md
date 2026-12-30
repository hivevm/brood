# API-app-ports-one-tab-each: The brood daemon holds every port between host and Workspace, and exposes an `appPort` on the host address it names

- **Status:** 🟡 proposed
- **Date:** 2026-12-30
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood daemon`, `brood up`, `brood forward`, and `brood serve`, the web UI
- **Supersedes:** [API-daemon-exposes-app-ports](API-daemon-exposes-app-ports.md)

## Context

A Definition lists in `forwardPorts` the ports of servers in the container that the user opens on
the host, such as a web server on port 8000. VS Code serves each on the host's `localhost`, and
forwards the ports a process opens while the container runs, under the attributes `portsAttributes`
gives them. G-24 asks the same of Brood, for TCP and for UDP, unless a port's `onAutoForward` is
`ignore` or the Workspace runs on the host's own network. G-25 asks that the forwards stay served
by a `brood daemon` while `brood` is gone, until the Workspace stops or the daemon is stopped.

`appPort` is the older way to name a port the host reaches. A Definition that names it starts in
VS Code and Docker, and Brood reads it like `forwardPorts`. The project opamp-fleet names
`"appPort": "0.0.0.0:4320:4320"`, as Docker's `-p` takes it. G-26 asks that a port of `appPort` with
a host address be served on that address, a Git URL's only where the user allows it. A user of the
web UI reaches a forward at its address on the host.

The other direction exists too. A process in the Workspace reaches a port of the host's loopback
that its Definition or the user names (G-27). The Brood Server listens on the container's loopback
for it, by the call `Listen`
([SEC-host-ports-allowed-per-start §1](SEC-host-ports-allowed-per-start.md)).

On 2026-12-23 the maintainer set the principle this ADR follows. A Workspace is a sandbox towards
the host: it gets the host's folders, ports, and the like only where Brood is told to allow them.
The Workspace's own ports are another matter. Exposing them, beyond the host's loopback too, must be
possible.

Forces:

- **The tunnel is the only way in.** Every byte between host and container goes through the Exec
  Tunnel. gRPC carries many streams on the tunnel's one HTTP/2 connection.
- **A host port lives as long as the process that holds it.** `brood up` ends once the Workspace
  runs. `brood forward` and `brood serve` end when the user stops them. Only a process of its own
  outlives them.
- **One holder.** Where `brood serve`, `brood forward`, and a daemon each held forwards, they
  contended. Two held the same ports, and one went a port up. One took over ports that a daemon
  started again then needed. The maintainer chose the daemon as the only holder on 2026-12-07. The
  engine publishes nothing. An exposed port must not bring the engine's `-p` back, which is fixed
  at the create and contends between Workspaces.
- **A port the user names for one run.** `brood forward --host-port` reaches a host port while the
  user works, without a change to the Definition. It contends with nothing: the daemon holds the
  ports of the label `brood.host-ports`, and the command the ports it names.
- **What counts as a listener.** A UDP port in the container's ephemeral range is a client's socket,
  such as a resolver's. A Workspace on the host's own network has its ports on the host already, and
  a holder there would find its own listeners and forward them again.
- **No service of the system.** The maintainer declined to install a service of systemd or launchd;
  the daemon starts on demand.
- **The inward direction stays shut.** An exposed port carries connections from outside into the
  container. It gives the Workspace nothing of the host.
- **A Git URL's Definition.** The specification forbids opening a port of the host because a Git
  URL's `devcontainer.json` asks for it, without the user's instruction. An exposed port is such a
  port.
- **One tab per address.** The earlier decision opened a forward's link in a new tab. Each click
  then left one more tab of the same application behind. The maintainer asked that a second click
  load the tab already open. A page reaches a tab it opened by its name, and Chromium finds the tab
  by its name only while the tab keeps its `opener`. A test in a headless Chromium on 2026-12-30
  showed it: without the `opener`, each of three clicks opened a tab of its own. With it, all three
  loaded one tab.

## Decision

We will hold every port between host and Workspace in the `brood daemon`, with
`brood forward --host-port` beside it, and expose an `appPort` on the host address it names.

1. **Subset.** These join the subset of
   [API-definition-subset-grown-by-adrs §3](API-definition-subset-grown-by-adrs.md):
   - `forwardPorts`, as a list of port numbers from 1 to 65535. A string such as `"db:5432"` must be
     refused by name.
   - `portsAttributes`, keyed by a port number or a range `<from>-<to>`. Of each entry, Brood must
     interpret `label`, `onAutoForward`, `requireLocalPort`, and `protocol`. It must accept
     `elevateIfNeeded` as not acted on, and refuse any other key by name.
   - `otherPortsAttributes`, the same keys, for every port no entry names.
2. **Record.** The label `devcontainer.metadata` of the Workspace's container holds `forwardPorts`,
   `portsAttributes`, and `otherPortsAttributes` as the Definition gives them.
3. **Calls.**
   - `Connect` carries one TCP connection.
   - `Datagrams` carries the datagrams of one UDP port both ways. Each datagram names the host's
     source, so that an answer goes back to it.
   - `WatchPorts` streams each port a process in the container starts or stops listening on. The
     Brood Server reads them from `/proc/net/{tcp,tcp6,udp,udp6}` at most once a second.
   - A TCP port counts in the state `LISTEN`, on any address of the container.
   - A UDP port counts while bound and not connected, outside the container's ephemeral range of
     `ip_local_port_range`. A port inside it is a client's socket.
4. **Inside.**
   - For a forward, the Brood Server connects or sends to `127.0.0.1` of the container at the port,
     and to `::1` where that is refused.
   - The Brood Server listens on no port for a forward.
   - It listens on the container's loopback only for a `Listen`
     ([SEC-host-ports-allowed-per-start §1](SEC-host-ports-allowed-per-start.md)).
5. **Which ports.**
   - The ports of `forwardPorts` are forwarded once the Workspace runs.
   - A port found by `WatchPorts` is forwarded unless its `onAutoForward` is `ignore`.
   - `silent` forwards it without a notice. `notify`, the default, `openBrowser`, and `openPreview`
     forward it with a notice to the user who shows the forwards.
   - A found port no longer listened on is no longer served.
   - A Workspace on the host's own network has no found port forwarded: its ports are the host's.
6. **Host port.**
   - The daemon serves a port on the host's `127.0.0.1` at the same port.
   - Where that port is taken, it serves the next free port above it and names both. Where
     `requireLocalPort` is `true`, it serves none and names the port taken.
   - An `appPort` with an address is served on that address alone, as clause 13 says.
7. **Protocol.** `protocol` `http` or `https` is shown with the port, and nothing else changes. UDP
   is decided by the call `WatchPorts` found, or by an entry of `forwardPorts` in `portsAttributes`
   with `"protocol": "udp"`, a value Brood adds to the specification's.
8. **One daemon per user.**
   - The daemon must listen on a Unix socket `daemon.sock` in `$XDG_RUNTIME_DIR/brood/`, or in
     `/tmp/brood-<uid>/` where that variable is unset.
   - The directory must belong to the user, with the mode `0700`. The daemon must refuse another, as
     the Brood Server refuses its own
     ([API-server-relay-and-listen-ports §2](API-server-relay-and-listen-ports.md)).
   - It must take an exclusive lock there before it listens, so that two starts end with one.
9. **The holders.**
   - The daemon alone holds forwards.
   - The daemon holds the host ports that the label `brood.host-ports` names
     ([SEC-host-ports-allowed-per-start §3](SEC-host-ports-allowed-per-start.md)).
   - `brood forward --host-port` alone holds host ports beside the daemon. It holds the ports it
     names while it runs.
   - The daemon finds the running Workspaces by their labels every few seconds. It holds the
     forwards and the host ports of each.
   - It closes a Workspace's host ports when the Workspace stops, as its Exec Tunnel ends.
   - It listens on the host's `127.0.0.1` for forwards, and on its Unix socket for its clients.
   - It listens on another address only for an `appPort` that the label `brood.exposed` names.
     It opens no other port.
10. **Start.**
    - `brood up`, `brood forward`, and `brood serve` must start the daemon where none of their
      version answers on its socket.
    - It runs as a process of its own, in a session of its own, that outlives them.
    - A daemon of another version is stopped first.
    - `brood daemon` runs it in the foreground.
11. **Clients.**
    - `brood forward [<name>]` must show the daemon's forwards of a Workspace until the Workspace
      stops or the user stops it. A found port that asks for a notice gets one.
    - `brood serve` must show the daemon's forwards in the list of the Workspaces.
    - `brood daemon status` must list them all, and `brood daemon stop` must end the daemon, which
      closes every forward it holds.
    - Each shows a forward with its label, its host port, its protocol, or the error that keeps it
      closed.
    - `brood forward` and `brood serve` hold no forward themselves. Where the daemon does not start
      or answers no more, they name why.
12. **No system service.** Brood must not install a service of systemd, launchd, or any other
    service manager.
13. **`appPort`.** `appPort` joins the subset of
    [API-definition-subset-grown-by-adrs §3](API-definition-subset-grown-by-adrs.md).
    - It is a port, a string of a port, a string `<host>:<container>`, a string
      `<address>:<host>:<container>`, or a list of these.
    - Each port is forwarded as one of `forwardPorts`.
    - A pair of two numbers serves the port in the container at the host port given. It refuses
      another one, as `requireLocalPort` does.
    - An address is an IPv4 address, or an IPv6 address in brackets, such as `0.0.0.0` or `[::]`.
      Brood must refuse a host name, and any other text, by name.
    - A triple serves the port in the container at the host port given, on that address alone.
      It refuses another port, as a pair does.
    - An address the host lacks fails at the daemon's listen. The forward names that error.
    - Brood must refuse two entries of one host port, whatever their addresses.
    - The engine publishes nothing.
14. **The web UI.** Each forward the daemon serves over TCP is a link to its address on the host. It
    opens in a tab named by that address. A second click loads that tab again, where the browser
    still has it. The tab keeps its `opener`, and the API's `no-referrer` policy sends no
    referrer.
    - A port on `0.0.0.0` links to `127.0.0.1`, and one on `[::]` to `[::1]`.
    - Each other address links to that address.
15. **Trust.**
    - A local folder's Definition exposes its `appPort` on the address it names.
    - A Git URL's does so only where the start was given `--allow-exposure`. The API's start takes
      `allowExposure`.
    - Without it, a new container of a Git URL serves such a port on `127.0.0.1` alone. The phase
      `not-applied` names each address left out and the option.
    - `brood up` records each address that holds, with its ports, in the container's label
      `brood.exposed`. A container keeps the label it was created with.
    - Brood must refuse the start of an existing container of a Git URL whose label
      `brood.exposed` names an address, where this start does not allow it. The refusal names
      `--allow-exposure`, and `brood rm`, after which `brood up` creates the container anew.
    - The web UI must offer `allowExposure` where a start of a Git URL is refused for it.

**Out of scope:**

- an address for `forwardPorts` or for a found port, which stay on the host's loopback;
- an address that the user names outside the Definition, such as an option of `brood forward`;
- a firewall of the host, which Brood neither opens nor checks;
- forwarding to another host than the container, as `"db:5432"` asks;
- ports of another network namespace than the container's;
- a daemon that starts at login;
- holding anything but forwards and the host ports of
  [SEC-host-ports-allowed-per-start](SEC-host-ports-allowed-per-start.md);
- opening the browser for a port, which
  [API-host-browser-opened-on-request](API-host-browser-opened-on-request.md) decides.

## Latitude

None.

## Alternatives considered

- **The Brood Server listens on no port** — an earlier decision kept the server off every port. It
  did not stand: a Workspace reaches a host port through a listener on the container's loopback,
  opened for each `Listen`
  ([SEC-host-ports-allowed-per-start §1](SEC-host-ports-allowed-per-start.md)).
- **The daemon the only holder, `brood forward` holding none** — an earlier decision gave the daemon
  every port. It did not stand: a host port the user names with `brood forward --host-port` lives
  for one run, and the daemon holds only the host ports a Definition names.
- **The daemon holds forwards alone, and no host port** — the same decision left host ports out of
  scope. It did not stand once a Workspace reached the host's loopback (G-27).
- **`brood forward --host-port` hands its ports to the daemon** — the daemon would hold a port past
  the command that named it. The user names such a port for one run, and the daemon has no record of
  it but the label, which `brood up` writes.
- **Forwards held in the foreground by `brood forward` or `brood serve`** — an earlier decision
  served the TCP ports of `forwardPorts` alone, each at the same host port or with an error, while
  one of these commands ran. A forward ended with the command, which G-25 rules out. It found no
  port a process opened (G-24).
- **Three holders** — the next decisions added found ports, the attributes, and UDP, and a
  `brood daemon` beside `brood forward` and `brood serve`, each of which held forwards where no
  daemon ran. The reviews of PR #35 found them contending three times. The maintainer chose one
  holder.
- **`brood serve` holds the forwards where no daemon runs** — a daemon started later finds its ports
  taken, and its forwards go one port up.
- **`brood up` holds the forwards** — `brood up` ends once the Workspace runs.
- **`brood forward --detach`, one process per Workspace** — one more process per Workspace, and
  nothing finds them all again.
- **A user service of systemd or launchd** — robust, but per platform, and it installs into the
  user's system, which the maintainer declined.
- **The Brood Server holds the forwards** — it lives in the container and cannot listen on the host.
- **Each link in a new tab** — the earlier decision. A tab piled up with each click on the same
  forward.
- **A named target with `noopener`, or its `opener` set to `null` once it opened** — Chromium no
  longer finds such a tab by its name, so each click opened a new tab again. The maintainer chose
  the tab that is loaded again over the protection of `noopener`.
- **A listening socket of the Brood Server in the container for a forward** — a forward dials inside
  the container, and needs no listener there.
- **The engine's port publishing** (`-p 8000:8000`) — fixed when the container is created, and the
  engine opens the port on every interface where the user does not name one.
- **One Exec Tunnel per connection** — a new exec and Handshake for each connection a browser opens;
  gRPC already carries many streams on one tunnel.
- **Polling `ss` or `netstat` in the container** — a tool many images lack; `/proc/net` is there
  wherever Linux is.
- **inotify or netlink for listening sockets** — no event exists for a socket that starts to listen;
  Linux offers `sock_diag` dumps, which are a poll too.
- **Every bound UDP port found** — a resolver's socket opens and closes a forward each time.
- **UDP as raw datagrams without a source** — an answer cannot find the host's client.
- **Publish `appPort` through the engine** — `-p` is fixed when the container is created, and fails
  for a port another Workspace publishes. The daemon already holds every forward.
- **Every forward on the host's loopback, an address in `appPort` refused** — an earlier decision
  held every port in the daemon as this one does, and read `appPort` as a port, a string of a port,
  `<host>:<container>`, or a list of these. It served every forward on the host's `127.0.0.1` alone.
  It did not stand: the start of opamp-fleet, whose `appPort` names `0.0.0.0`, was refused. A
  Definition that VS Code and Docker start failed in Brood, and the user could not expose a
  Workspace's port beyond the host's loopback, which the maintainer's principle of 2026-12-23
  allows.
- **Keep refusing `appPort` altogether** — a Definition that VS Code starts would fail in Brood,
  though `forwardPorts` serves the same need.
- **Accept the address and serve on the loopback all the same** — the Definition starts, but its
  port stays out of reach where it asks to be reached. The maintainer wants the exposure.
- **An address for `forwardPorts` and for found ports, or an option of `brood forward`** — the
  maintainer chose `appPort` alone, whose form the specification and Docker already know.
- **A host name as the address** — its answer may change between starts and between the check and
  the listen. An IP literal is what the daemon binds.
- **The loopback beside a named address** — Docker's `-p` binds the address named alone, and
  `0.0.0.0` covers the loopback where it is wanted.
- **A Git URL's address allowed without an option** — an exposure gives nothing of the host to
  the Workspace. But the specification forbids opening a host port for a Git URL's Definition
  without the user's instruction.
- **A Git URL's address never allowed** — the user could not expose a cloned project's port, even
  on purpose.
- **The permission asked at each start and kept nowhere** — the daemon reads the addresses from a
  label, and a container keeps its labels. `hostPorts` records its ports the same way.
- **Show each forward in the web UI as text** — the user would copy its address into the browser by
  hand.

## Sources / Prior art

- Dev Container JSON reference, `forwardPorts` and `appPort` —
  <https://containers.dev/implementors/json_reference/#general-properties>.
- Dev Container JSON reference, `portsAttributes`, `otherPortsAttributes`, and `onAutoForward` —
  <https://containers.dev/implementors/json_reference/#port-attributes>.
- VS Code, automatic port forwarding of found ports —
  <https://code.visualstudio.com/docs/remote/containers#_forwarding-or-publishing-a-port>.
- gRPC streams over one HTTP/2 connection — <https://grpc.io/docs/what-is-grpc/core-concepts/>.
- HTML Living Standard, the rules for choosing a navigable and `window.open` —
  <https://html.spec.whatwg.org/multipage/document-sequences.html#the-rules-for-choosing-a-navigable>.
  This source is as known; it was not opened for this record.
- `kubectl port-forward`, which carries connections through the API server in the same way —
  <https://kubernetes.io/docs/tasks/access-application-cluster/port-forward-access-application-cluster/>.
- proc_net(5), the listening sockets in `/proc/net/tcp` and `/proc/net/udp` —
  <https://man7.org/linux/man-pages/man5/proc_net.5.html>.
- The kernel's `ip_local_port_range` —
  <https://www.kernel.org/doc/html/latest/networking/ip-sysctl.html>.
- The XDG Base Directory Specification, `XDG_RUNTIME_DIR` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- Docker, the address of a published port in `-p <address>:<host>:<container>` —
  <https://docs.docker.com/engine/network/port-publishing/>.
- The specification, G-24 to G-27, and *Threats & Forbidden Actions*: no port of the host opened
  for a Git URL's `devcontainer.json` without the user's instruction
  ([SPECIFICATION](../SPECIFICATION.md)).

## Consequences

- Positive:
  - a forward outlives the command that started it, and one process holds all of them;
  - no two holders contend for a port;
  - a server an agent starts in a Workspace is reachable from the host without a change to its
    Definition, and the container gets no port;
  - a Definition with `appPort` starts in Brood, its address included;
  - a Workspace's port can be reached from the network where its Definition asks for it;
  - one ADR names every holder of a port between host and Workspace.
- Negative / trade-offs:
  - A process of Brood runs on the host until it is stopped or the host restarts.
  - The daemon holds the engine's API, as `brood` does.
  - Without a daemon, no forward is held: a host where it cannot start forwards nothing.
  - A found port is served up to a second after it listens.
  - A UDP server in the ephemeral range is found by no holder; `forwardPorts` names it.
  - A UDP forward keeps a mapping per host source.
  - The daemon listens beyond the host's loopback where a Definition exposes a port. Whatever
    serves that port in the Workspace, an agent's server included, answers the network.
  - A local folder's Definition exposes a port without a question, as it is the user's own.
  - The firewall of the host may still block an exposed port. Brood does not say so.
  - The application in a forward's tab can send the web UI's tab to another address through
    `window.opener`. It reads nothing of the UI, as the two have different origins.
  - The browser the daemon opens for `onAutoForward` or `serverReadyAction` opens a tab of its own;
    the named tab is the web UI's alone.
- Follow-ups: starting the daemon at login.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- The tests of `brood-devcontainer` (`crates/brood-devcontainer/tests/definition.rs`,
  `crates/brood-devcontainer/src/brood.rs`) cover:
  - `forwardPorts`, `portsAttributes`, and `otherPortsAttributes`, and the refusal of an unknown key
    by name;
  - `appPort` in each form, a triple with an IPv4 and an IPv6 address included;
  - the refusal of a host name, of an address without brackets for IPv6, and of two entries of one
    host port.
- In-process tests (`crates/brood-server/src/ports.rs`, `crates/brood-server/tests/stdio.rs`,
  `crates/brood-client/tests/forward.rs`) cover:
  - `WatchPorts` against a listener the test opens, and the ephemeral range;
  - `Connect` and `Datagrams` against a TCP server and a UDP echo;
  - the choice of a host port, and a listen on the address a triple names.
- Tests of `brood-core` (`crates/brood-core/src/workspace.rs`, `crates/brood-core/src/docker.rs`)
  cover:
  - the forwarded ports read from the label `devcontainer.metadata`;
  - a Workspace's container found by its name;
  - the label `brood.exposed` of a local folder's start, and of a Git URL's with and without
    `--allow-exposure`;
  - the phase `not-applied` of a Git URL's address left out;
  - the refusal of an existing container of a Git URL whose label exposes, without the option;
  - a start that names the exposure the container lacks.
- A test of `brood-core` (`crates/brood-core/src/rebuild.rs`) finds a rebuild without options
  keeping the exposure of the old container.
- Tests of `brood-cli` (`crates/brood-cli/src/daemon.rs`, `crates/brood-cli/tests/daemon.rs`) check:
  - the socket directory's owner and mode, and its refusal;
  - the lock that keeps one daemon;
  - `daemon status` and `daemon stop`;
  - that `brood serve` and `brood forward` hold no forward of their own.
- Tests of `brood-api` (`crates/brood-api/src/lib.rs`, `crates/brood-api/tests/api.rs`) check:
  - the holder holds a running Workspace's forwards, `brood serve` shows them, and a stop frees
    them;
  - a taken host port is served at the next free one, and both are named;
  - a Workspace on the host's own network has no found port forwarded;
  - a pair of `appPort` is served at its host port, and a triple on its address alone;
  - the daemon listens on no address but the loopback where no label exposes one;
  - the start takes `allowExposure`.
- Engine tests (`crates/brood-cli/tests/workspaces.rs`):
  - a server started in a Workspace is found and forwarded;
  - a Workspace's port is forwarded after `brood up` ended.

**Not mechanically decidable:** clause 14. The review of each change to the web UI checks the links
of the UI.
