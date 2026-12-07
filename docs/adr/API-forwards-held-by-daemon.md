# API-forwards-held-by-daemon: The brood daemon alone holds the forwards of every Workspace, the ports it names and the ports it opens

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood daemon`, `brood up`, `brood forward`, and `brood serve`
- **Supersedes:** [API-ports-found-and-forwarded](API-ports-found-and-forwarded.md), [ARC-host-daemon-holds-forwards](ARC-host-daemon-holds-forwards.md)

## Context

Two ADRs decide the forwards of a Workspace.
[API-ports-found-and-forwarded](API-ports-found-and-forwarded.md) decides which ports are served,
under which attributes, and over which calls.
[ARC-host-daemon-holds-forwards](ARC-host-daemon-holds-forwards.md) decides that a `brood daemon`
holds them while `brood` is gone (G-20, G-21).

Both left three holders: the daemon, and `brood serve` and `brood forward` where no daemon runs.
The reviews of PR #35 found them contending three times:
- `serve` and the daemon held the same ports, and the daemon's went one port up;
- `serve` took over ports that a daemon started again then needed;
- under the host's own network, a holder found its own listeners and forwarded them again.

The implementation also went past both ADRs, which the design revision of 2026-12-07 found:
- `brood serve` starts the daemon too, and a daemon of another version is stopped first;
- a UDP port in the container's ephemeral range is a client's socket, and is not found;
- a Workspace on the host's own network has its ports on the host already.

On 2026-12-07 the maintainer chose the daemon as the only holder. `brood serve` and `brood
forward` show its forwards. The two decisions have grown into one, which this ADR records.

## Decision

We will hold the forwards of every running Workspace in the `brood daemon` alone, which `brood
up`, `brood forward`, and `brood serve` start, and which they only show.

1. **Subset.** These join the subset of
   [API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md):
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
4. **Inside.** The Brood Server connects or sends to `127.0.0.1` of the container at the port, and
   to `::1` where that is refused. It listens on no port.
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
     ([API-server-relay-and-stop-byte §2](API-server-relay-and-stop-byte.md)).
   - It must take an exclusive lock there before it listens, so that two starts end with one.
9. **The only holder.** The daemon alone holds forwards.
   - It finds the running Workspaces by their labels every few seconds, and holds the forwards of
     each.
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
    - Where the daemon does not start or answers no more, `brood forward` and `brood serve` hold
      no forward themselves. They name why.
12. **No system service.** Brood must not install a service of systemd, launchd, or any other
    service manager.

**Out of scope:**

- forwarding to another host than the container, as `"db:5432"` asks;
- ports of another network namespace than the container's;
- opening a browser;
- a daemon that starts at login;
- holding anything but forwards.

## Latitude

None.

## Alternatives considered

- **Three holders, as API-ports-found-and-forwarded and ARC-host-daemon-holds-forwards leave
  them** — the reviews of PR #35 found them contending three times. The maintainer chose one.
- **`brood serve` holds the forwards where no daemon runs** — a daemon started later finds its
  ports taken, and its forwards go one port up.
- **`brood forward --detach`, one process per Workspace** — one more process per Workspace, and
  nothing finds them all again.
- **A user service of systemd or launchd** — robust, but per platform, and it installs into the
  user's system, which the maintainer declined.
- **The Brood Server holds the forwards** — it lives in the container and cannot listen on the
  host.
- **Polling `ss` or `netstat` in the container** — a tool many images lack; `/proc/net` is there
  wherever Linux is.
- **Every bound UDP port found** — a resolver's socket opens and closes a forward each time.
- **UDP as raw datagrams without a source** — an answer could not find the host's client.

## Sources / Prior art

- Dev Container JSON reference, `portsAttributes` and `otherPortsAttributes` —
  <https://containers.dev/implementors/json_reference/#port-attributes>.
- VS Code, automatic port forwarding of found ports —
  <https://code.visualstudio.com/docs/remote/containers#_forwarding-or-publishing-a-port>.
- proc_net(5), the listening sockets in `/proc/net/tcp` and `/proc/net/udp` —
  <https://man7.org/linux/man-pages/man5/proc_net.5.html>.
- The kernel's `ip_local_port_range` —
  <https://www.kernel.org/doc/html/latest/networking/ip-sysctl.html>.
- The XDG Base Directory Specification, `XDG_RUNTIME_DIR` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.

## Consequences

- Positive:
  - a forward outlives the command that started it, and one process holds all of them;
  - no two holders contend for a port;
  - a server an agent starts in a Workspace is reachable from the host without a change to its
    definition.
- Negative / trade-offs:
  - A process of Brood runs on the host until it is stopped or the host restarts.
  - Without a daemon, no forward is held: a host where it cannot start forwards nothing.
  - A found port is served up to a second after it listens.
  - A UDP server in the ephemeral range is found by no holder; `forwardPorts` names it.
  - A UDP forward keeps a mapping per host source.
- Follow-ups: starting the daemon at login.

## Enforcement

- The unit tests of `brood-devcontainer` parse `portsAttributes` and `otherPortsAttributes` and
  refuse an unknown key by name.
- In-process tests cover `WatchPorts` against a listener the test opens, `Datagrams` against a
  UDP echo, the choice of a host port, and the ephemeral range.
- Tests of `brood-cli` check:
  - the socket directory's owner and mode, and its refusal;
  - the lock that keeps one daemon;
  - `daemon status` and `daemon stop`;
  - that `brood serve` and `brood forward` hold no forward of their own.
- Engine tests:
  - a server started in a Workspace is found and forwarded;
  - a Workspace's port is forwarded after `brood up` ended.

Each cites this ADR with a `Verifies:` marker.
