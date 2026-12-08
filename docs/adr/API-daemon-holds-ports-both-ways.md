# API-daemon-holds-ports-both-ways: The brood daemon holds every port between host and Workspace in both directions, `brood forward --host-port` alone beside it, and opens the host's browser where a port asks

- **Status:** 🟡 proposed
- **Date:** 2026-12-08
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood daemon`, `brood up`, `brood forward`, and `brood serve`, the web UI
- **Supersedes:** [API-forwards-held-by-daemon](API-forwards-held-by-daemon.md), [API-host-browser-opened-for-ports](API-host-browser-opened-for-ports.md)

## Context

A Definition lists in `forwardPorts` the ports of servers in the container that the user opens on
the host, such as a web server on port 8000. VS Code serves each on the host's `localhost`, and
forwards the ports a process opens while the container runs, under the attributes
`portsAttributes` gives them. G-18 asks the same of Brood, for TCP and for UDP, unless a port's
`onAutoForward` is `ignore` or the Workspace runs on the host's own network. G-19 asks that the
forwards stay served while `brood` is gone, until the Workspace stops or the user stops them.

VS Code goes one step further. A port whose `onAutoForward` is `openBrowser` or `openPreview`
opens in the host's browser once it is forwarded. G-27 asks the same of Brood. `appPort` is the
older way to name a port the host reaches. The specification publishes it on the host. A
Definition that names it starts in VS Code, and the maintainer asked that Brood read it like
`forwardPorts`. A user of the web UI reaches a forward at its address on the host.

The other direction exists too. A process in the Workspace reaches a port of the host's loopback
that its Definition or the user names (G-25). The Brood Server listens on the container's
loopback for it, by the call `Listen`
([SEC-host-ports-refuse-the-engine §1](SEC-host-ports-refuse-the-engine.md)).

This ADR restates two accepted ADRs in one, in today's words.
[API-forwards-held-by-daemon](API-forwards-held-by-daemon.md) decided the forwards and their
holder. [API-host-browser-opened-for-ports](API-host-browser-opened-for-ports.md) decided the
browser, `appPort`, and the links of the web UI. The system moved past three of the older
clauses, and the design revision of 2026-12-08 found them:

- Clause 4 of API-forwards-held-by-daemon said the Brood Server listens on no port. It listens on
  the container's loopback for each `Listen`.
- Its clause 9 said the daemon alone holds forwards, and its clause 11 that `brood forward`
  holds none. The daemon holds the host ports a Definition names, and `brood forward
  --host-port` holds host ports while it runs.
- Its *Out of scope* excluded holding anything but forwards. The daemon holds host ports.

Forces:

- **The tunnel is the only way in.** Every byte between host and container goes through the
  Exec Tunnel. gRPC carries many streams on the tunnel's one HTTP/2 connection.
- **A host port lives as long as the process that holds it.** `brood up` ends once the Workspace
  runs. `brood forward` and `brood serve` end when the user stops them. Only a process of its own
  outlives them.
- **One holder.** Where `brood serve`, `brood forward`, and a daemon each held forwards, they
  contended. Two held the same ports, and one went a port up. One took over ports that a daemon
  started again then needed. The maintainer chose the daemon as the only holder on 2026-12-07.
- **A port the user names for one run.** `brood forward --host-port` reaches a host port while
  the user works, without a change to the Definition. It contends with nothing: the daemon holds
  the ports of the label `brood.host-ports`, and the command the ports it names.
- **What counts as a listener.** A UDP port in the container's ephemeral range is a client's
  socket, such as a resolver's. A Workspace on the host's own network has its ports on the host
  already, and a holder there would find its own listeners and forward them again.
- **No service of the system.** The maintainer declined to install a service of systemd or
  launchd; the daemon starts on demand.
- **Trust.** A URL Brood opens can come from a repository's files or from what a program in the
  Workspace prints. Neither is trusted beyond its Workspace (*Threats & Forbidden Actions* of the
  specification).

## Decision

We will hold every port between host and Workspace in the `brood daemon` and in `brood forward
--host-port` alone, and open the browser where a port asks.

1. **Subset.** These join the subset of
   [API-subset-grown-by-accepted-adrs §3](API-subset-grown-by-accepted-adrs.md):
   - `forwardPorts`, as a list of port numbers from 1 to 65535. A string such as `"db:5432"` must
     be refused by name.
   - `portsAttributes`, keyed by a port number or a range `<from>-<to>`. Of each entry, Brood must
     interpret `label`, `onAutoForward`, `requireLocalPort`, and `protocol`. It must accept
     `elevateIfNeeded` as not acted on, and refuse any other key by name.
   - `otherPortsAttributes`, the same keys, for every port no entry names.
2. **Record.** The label `devcontainer.metadata` of the Workspace's container holds
   `forwardPorts`, `portsAttributes`, and `otherPortsAttributes` as the Definition gives them.
3. **Calls.**
   - `Connect` carries one TCP connection.
   - `Datagrams` carries the datagrams of one UDP port both ways. Each datagram names the host's
     source, so that an answer goes back to it.
   - `WatchPorts` streams each port a process in the container starts or stops listening on.
     The Brood Server reads them from `/proc/net/{tcp,tcp6,udp,udp6}` at most once a second.
   - A TCP port counts in the state `LISTEN`, on any address of the container.
   - A UDP port counts while bound and not connected, outside the container's ephemeral range of
     `ip_local_port_range`. A port inside it is a client's socket.
4. **Inside.**
   - For a forward, the Brood Server connects or sends to `127.0.0.1` of the container at the
     port, and to `::1` where that is refused.
   - The Brood Server listens on no port for a forward.
   - It listens on the container's loopback only for a `Listen`
     ([SEC-host-ports-refuse-the-engine §1](SEC-host-ports-refuse-the-engine.md)).
5. **Which ports.**
   - The ports of `forwardPorts` are forwarded once the Workspace runs.
   - A port found by `WatchPorts` is forwarded unless its `onAutoForward` is `ignore`.
   - `silent` forwards it without a notice. `notify`, the default, `openBrowser`, and
     `openPreview` forward it with a notice to the user who shows the forwards.
   - A found port no longer listened on is no longer served.
   - A Workspace on the host's own network has no found port forwarded: its ports are the host's.
6. **Host port.**
   - The daemon serves a port on the host's `127.0.0.1` at the same port.
   - Where that port is taken, it serves the next free port above it and names both. Where
     `requireLocalPort` is `true`, it serves none and names the port taken.
7. **Protocol.** `protocol` `http` or `https` is shown with the port, and nothing else changes.
   UDP is decided by the call `WatchPorts` found, or by an entry of `forwardPorts` in
   `portsAttributes` with `"protocol": "udp"`, a value Brood adds to the specification's.
8. **One daemon per user.**
   - The daemon must listen on a Unix socket `daemon.sock` in `$XDG_RUNTIME_DIR/brood/`, or in
     `/tmp/brood-<uid>/` where that variable is unset.
   - The directory must belong to the user, with the mode `0700`. The daemon must refuse
     another, as the Brood Server refuses its own
     ([API-server-relay-and-listen-ports §2](API-server-relay-and-listen-ports.md)).
   - It must take an exclusive lock there before it listens, so that two starts end with one.
9. **The holders.**
   - The daemon alone holds forwards.
   - The daemon holds the host ports that the label `brood.host-ports` names
     ([SEC-host-ports-refuse-the-engine §3](SEC-host-ports-refuse-the-engine.md)).
   - `brood forward --host-port` alone holds host ports beside the daemon. It holds the ports it
     names while it runs.
   - The daemon finds the running Workspaces by their labels every few seconds. It holds the
     forwards and the host ports of each.
   - It closes a Workspace's host ports when the Workspace stops, as its Exec Tunnel ends.
   - It listens only on the host's `127.0.0.1` for forwards, and on its Unix socket for its
     clients. It opens no other port.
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
    - `brood daemon status` must list them all, and `brood daemon stop` must end the daemon,
      which closes every forward it holds.
    - Each shows a forward with its label, its host port, its protocol, or the error that keeps it
      closed.
    - `brood forward` and `brood serve` hold no forward themselves. Where the daemon does not
      start or answers no more, they name why.
12. **No system service.** Brood must not install a service of systemd, launchd, or any other
    service manager.
13. **The opener.** Brood opens a URL on the host with the program `BROWSER` names, where it is
    set. Otherwise it uses `xdg-open` on Linux and `open` on macOS.
    - The program starts detached.
    - A program that is missing or fails is named once in the log of the process that called it.
      Nothing else fails.
    - Brood opens only a URL of `http` or `https`, without a space. Brood must refuse any other by
      name, since a URL can come from a repository's files or from what a program prints.
14. **`onAutoForward`.** Once the daemon serves a port whose attributes say `openBrowser` or
    `openPreview`, it opens `http://localhost:<host port>`. It opens `https://` where the port's
    `protocol` is `https`.
    - It does so once per port while the container runs, across the tunnels it opens to it. It
      does so again after the daemon itself restarts.
    - `openPreview` opens the browser too, since Brood has no preview of its own.
    - A UDP port opens nothing.
15. **`appPort`.** `appPort` joins the subset of
    [API-subset-grown-by-accepted-adrs §3](API-subset-grown-by-accepted-adrs.md). It is a port, a
    string of a port, a string `<host>:<container>`, or a list of these.
    - Each port is forwarded as one of `forwardPorts`.
    - A pair of two numbers serves the port in the container at the host port given. It refuses
      another one, as `requireLocalPort` does.
    - Brood must refuse two pairs of one host port.
    - The engine publishes nothing.
16. **The web UI.** Each forward the daemon serves over TCP is a link to its address on the host.
    It opens in a new tab.

**Out of scope:**

- forwarding to another host than the container, as `"db:5432"` asks;
- ports of another network namespace than the container's;
- a daemon that starts at login;
- holding anything but forwards and the host ports of
  [SEC-host-ports-refuse-the-engine](SEC-host-ports-refuse-the-engine.md);
- a preview inside the web UI;
- a browser on another host than the one the daemon runs on.

## Latitude

None.

## Alternatives considered

- **Keep the two ADRs and supersede only the clauses the system moved past** — three clauses of
  one ADR and the whole of the other govern one topic. A reader would assemble the holder of a
  port from three files.
- **`brood forward --host-port` hands its ports to the daemon** — the daemon would hold a port
  past the command that named it. The user names such a port for one run, and the daemon has no
  record of it but the label, which `brood up` writes.
- **Forwards held in the foreground by `brood forward` or `brood serve`** — an earlier decision
  served the TCP ports of `forwardPorts` alone, each at the same host port or with an error,
  while one of these commands ran. A forward ended with the command, which G-19 rules out. It
  found no port a process opened (G-18).
- **Three holders** — the next decisions added found ports, the attributes, and UDP, and a
  `brood daemon` beside `brood forward` and `brood serve`, each of which held forwards where no
  daemon ran. The reviews of PR #35 found them contending three times. The maintainer chose one
  holder.
- **`brood serve` holds the forwards where no daemon runs** — a daemon started later finds its
  ports taken, and its forwards go one port up.
- **`brood up` holds the forwards** — `brood up` ends once the Workspace runs.
- **`brood forward --detach`, one process per Workspace** — one more process per Workspace, and
  nothing finds them all again.
- **A user service of systemd or launchd** — robust, but per platform, and it installs into the
  user's system, which the maintainer declined.
- **The Brood Server holds the forwards** — it lives in the container and cannot listen on the
  host.
- **A listening socket of the Brood Server in the container for a forward** — a forward dials
  inside the container, and needs no listener there.
- **The engine's port publishing** (`-p 8000:8000`) — fixed when the container is created, and
  the engine opens the port on every interface where the user does not name one.
- **One Exec Tunnel per connection** — a new exec and Handshake for each connection a browser
  opens; gRPC already carries many streams on one tunnel.
- **Polling `ss` or `netstat` in the container** — a tool many images lack; `/proc/net` is there
  wherever Linux is.
- **inotify or netlink for listening sockets** — no event exists for a socket that starts to
  listen; Linux offers `sock_diag` dumps, which are a poll too.
- **Every bound UDP port found** — a resolver's socket opens and closes a forward each time.
- **UDP as raw datagrams without a source** — an answer cannot find the host's client.
- **Publish `appPort` through the engine** — `-p` binds the host's every interface, where Brood
  serves the loopback alone. It also fails for a port another Workspace publishes.
- **Keep refusing `appPort`** — a Definition that VS Code starts would fail in Brood, though
  `forwardPorts` already serves the same need.
- **Open the browser from the web UI** — a page opens a window only on a click; a port that
  starts later would open nothing.
- **Open each forward** — a database or a debugger's port would open a tab nobody wants. The
  attributes decide.
- **Show each forward in the web UI as text** — the user would copy its address into the browser
  by hand.

## Sources / Prior art

- Dev Container JSON reference, `forwardPorts` and `appPort` —
  <https://containers.dev/implementors/json_reference/#general-properties>.
- Dev Container JSON reference, `portsAttributes`, `otherPortsAttributes`, and `onAutoForward` —
  <https://containers.dev/implementors/json_reference/#port-attributes>.
- VS Code, automatic port forwarding of found ports —
  <https://code.visualstudio.com/docs/remote/containers#_forwarding-or-publishing-a-port>.
- gRPC streams over one HTTP/2 connection — <https://grpc.io/docs/what-is-grpc/core-concepts/>.
- `kubectl port-forward`, which carries connections through the API server in the same way —
  <https://kubernetes.io/docs/tasks/access-application-cluster/port-forward-access-application-cluster/>.
- proc_net(5), the listening sockets in `/proc/net/tcp` and `/proc/net/udp` —
  <https://man7.org/linux/man-pages/man5/proc_net.5.html>.
- The kernel's `ip_local_port_range` —
  <https://www.kernel.org/doc/html/latest/networking/ip-sysctl.html>.
- The XDG Base Directory Specification, `XDG_RUNTIME_DIR` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- The `BROWSER` variable, as `xdg-utils` and Python's `webbrowser` read it. This source was
  carried over from API-host-browser-opened-for-ports and not opened again.

## Consequences

- Positive:
  - a forward outlives the command that started it, and one process holds all of them;
  - no two holders contend for a port;
  - a server an agent starts in a Workspace is reachable from the host without a change to its
    Definition, and the container gets no port;
  - a Workspace's application opens on the host as it does in VS Code;
  - a Definition with `appPort` starts in Brood;
  - one ADR names every holder of a port between host and Workspace.
- Negative / trade-offs:
  - A process of Brood runs on the host until it is stopped or the host restarts.
  - The daemon holds the engine's API, as `brood` does.
  - Without a daemon, no forward is held: a host where it cannot start forwards nothing.
  - A found port is served up to a second after it listens.
  - A UDP server in the ephemeral range is found by no holder; `forwardPorts` names it.
  - A UDP forward keeps a mapping per host source.
  - The daemon opens the browser of the session it started in. A daemon started from a terminal
    without a display opens nothing, and names it once.
- Follow-ups: starting the daemon at login.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- The tests of `brood-devcontainer` (`crates/brood-devcontainer/tests/definition.rs`,
  `crates/brood-devcontainer/src/brood.rs`) cover:
  - `forwardPorts`, `portsAttributes`, and `otherPortsAttributes`, and the refusal of an unknown
    key by name;
  - `appPort` in each form, and the refusal of another.
- In-process tests (`crates/brood-server/src/ports.rs`, `crates/brood-server/tests/stdio.rs`,
  `crates/brood-client/tests/forward.rs`) cover:
  - `WatchPorts` against a listener the test opens, and the ephemeral range;
  - `Connect` and `Datagrams` against a TCP server and a UDP echo;
  - the choice of a host port.
- Tests of `brood-core` (`crates/brood-core/src/workspace.rs`, `crates/brood-core/src/docker.rs`,
  `crates/brood-core/src/opener.rs`) cover:
  - the forwarded ports read from the label `devcontainer.metadata`;
  - a Workspace's container found by its name;
  - the program `BROWSER` names run, and a URL of another scheme refused.
- Tests of `brood-cli` (`crates/brood-cli/src/daemon.rs`, `crates/brood-cli/tests/daemon.rs`)
  check:
  - the socket directory's owner and mode, and its refusal;
  - the lock that keeps one daemon;
  - `daemon status` and `daemon stop`;
  - that `brood serve` and `brood forward` hold no forward of their own.
- Tests of `brood-api` (`crates/brood-api/src/lib.rs`, `crates/brood-api/tests/api.rs`) check:
  - the holder holds a running Workspace's forwards, `brood serve` shows them, and a stop frees
    them;
  - a taken host port is served at the next free one, and both are named;
  - a Workspace on the host's own network has no found port forwarded;
  - the opener is called once for a port with `openBrowser`, and not for one with `notify`;
  - a pair of `appPort` is served at its host port.
- Engine tests (`crates/brood-cli/tests/workspaces.rs`):
  - a server started in a Workspace is found and forwarded;
  - a Workspace's port is forwarded after `brood up` ended.

**Not mechanically decidable:** clause 16. The review of each change to the web UI checks the
links of the UI.
