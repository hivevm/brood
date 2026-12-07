# API-ports-found-and-forwarded: Brood forwards the ports a Workspace names and the ports it opens, TCP and UDP, under their attributes

- **Status:** ⚪ superseded by [API-forwards-held-by-daemon](API-forwards-held-by-daemon.md)
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood forward`, `brood serve`, and `brood daemon`
- **Supersedes:** [API-ports-forwarded-through-tunnel](API-ports-forwarded-through-tunnel.md)

## Context

[API-ports-forwarded-through-tunnel](API-ports-forwarded-through-tunnel.md) serves the
`forwardPorts` of a Workspace on the host's `127.0.0.1`, one TCP port to the same port, and
carries each connection through the Exec Tunnel as a call `Connect`. It left out three things,
which the maintainer asked for on 2026-12-06 (G-18):

- ports a process opens while the Workspace runs, as VS Code forwards them;
- `portsAttributes` and `otherPortsAttributes`;
- UDP.

The holder of the forwards, `brood forward` or `brood serve`, ends with `brood`; the maintainer
chose a `brood daemon` on the host to hold them on
([ARC-host-daemon-holds-forwards](ARC-host-daemon-holds-forwards.md), G-19).

## Decision

We will forward the ports a Workspace names and the ports it opens, TCP and UDP, under their
attributes.

1. **Subset.** These join the subset of
   [API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md):
   - `forwardPorts`, as a list of port numbers from 1 to 65535. A string such as `"db:5432"` must
     be refused by name.
   - `portsAttributes`, keyed by a port number or a range `<from>-<to>`. Of each entry, Brood must
     interpret `label`, `onAutoForward`, `requireLocalPort`, and `protocol`, and must accept
     `elevateIfNeeded` as not acted on. It must refuse any other key by name.
   - `otherPortsAttributes`, the same keys, for every port no entry names.
2. **Record.** The label `devcontainer.metadata` of the Workspace's container holds
   `forwardPorts`, `portsAttributes`, and `otherPortsAttributes` as the Definition gives them.
3. **Calls.**
   - `Connect` carries one TCP connection, as before.
   - `Datagrams` carries the datagrams of one UDP port both ways. Each datagram names the host's
     source, so that an answer goes back to it.
   - `WatchPorts` streams each port a process in the container starts or stops listening on. A
     TCP port listens in the state `LISTEN`; a UDP port is bound. Either counts on any address of
     the container. The Brood Server reads them from `/proc/net/{tcp,tcp6,udp,udp6}` at most once
     a second.
4. **Inside.** The Brood Server connects or sends to `127.0.0.1` of the container at the port, and
   to `::1` where that is refused. It listens on no port.
5. **Which ports.**
   - The ports of `forwardPorts` are forwarded once the Workspace runs.
   - A port found by `WatchPorts` is forwarded unless its `onAutoForward` is `ignore`.
   - `silent` forwards it without a notice. `notify`, the default, `openBrowser`, and
     `openPreview` forward it with a notice to the holder's user.
   - A port no longer listened on is no longer served.
6. **Host port.**
   - A holder serves a port on the host's `127.0.0.1` at the same port.
   - Where that port is taken, it serves the next free port above it and names both. Where
     `requireLocalPort` is `true`, it serves none and names the port taken.
7. **Protocol.** `protocol` `http` or `https` is shown with the port, and nothing else changes.
   UDP is decided by the call `WatchPorts` found, or by an entry of `forwardPorts` in
   `portsAttributes` with `"protocol": "udp"`, a value Brood adds to the specification's.
8. **Holders.** `brood daemon` holds the forwards of every running Workspace while it runs. `brood
   forward [<name>]` holds a Workspace's in the foreground where no daemon runs. `brood serve`
   shows the daemon's forwards, or holds them itself where no daemon runs. Each shows a forward
   with its label, its host port, its protocol, or the error that keeps it closed.
9. **End.** When the Workspace stops, its Exec Tunnel ends, and the holder closes the Workspace's
   host ports.

**Out of scope:**

- forwarding to another host than the container, as `"db:5432"` asks;
- ports of another network namespace than the container's;
- opening a browser.

## Latitude

None.

## Alternatives considered

- **API-ports-forwarded-through-tunnel as it stands** — no found ports, no attributes, no UDP.
- **Polling `ss` or `netstat` in the container** — a tool many images lack; `/proc/net` is there
  wherever Linux is.
- **inotify or netlink for listening sockets** — no event exists for a socket that starts to
  listen; Linux offers `sock_diag` dumps, which are a poll too.
- **UDP as raw datagrams without a source** — an answer could not find the host's client.

## Sources / Prior art

- Dev Container JSON reference, `portsAttributes` and `otherPortsAttributes` —
  <https://containers.dev/implementors/json_reference/#port-attributes>.
- VS Code, automatic port forwarding of found ports —
  <https://code.visualstudio.com/docs/remote/containers#_forwarding-or-publishing-a-port>.
- proc_net(5), the listening sockets in `/proc/net/tcp` and `/proc/net/udp` —
  <https://man7.org/linux/man-pages/man5/proc_net.5.html>.

## Consequences

- Positive: a server an agent starts in a Workspace is reachable from the host without a change to
  its definition.
- Negative / trade-offs:
  - A port found is served up to a second after it listens.
  - A UDP forward keeps a mapping per host source.
  - The protocol version rises.
- Follow-ups: none.

## Enforcement

- The unit tests of `brood-devcontainer` parse `portsAttributes` and `otherPortsAttributes` and
  refuse an unknown key by name.
- In-process tests cover `WatchPorts` against a listener the test opens, `Datagrams` against a
  UDP echo, and the choice of a host port.
- An engine test starts a server in a Workspace and finds it forwarded.

Each cites this ADR with a `Verifies:` marker.
