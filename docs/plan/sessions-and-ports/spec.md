# Spec: Sessions to watch and end, a tunnel that reattaches, and ports found, kept, and in UDP

## Problem

Persistent Sessions left gaps a developer meets in a working day:
- a hung Session can be ended only by attaching to it;
- a second person, or the UI beside the CLI, cannot look at an agent's terminal without taking
  it over;
- Ctrl-P is taken by the detach keys, which a shell user wants for its history;
- a network blip detaches at once.

On the ports' side:
- a server an agent starts in a Workspace is not reachable unless `forwardPorts` named it;
- `portsAttributes` is refused;
- UDP is not forwarded;
- every forward closes when `brood` ends.

Folders of old Brood Servers pile up under `/opt/brood/`.

## Solution

- **End a Session.** `brood kill <id>` ends a Session, as does a button in the UI.
- **Watch a Session.** `brood attach --watch <id>` and the UI watch a Session without taking it
  over.
- **Choose the detach keys.** `--detach-keys` or `BROOD_DETACH_KEYS` set them.
- **Reattach.** A broken tunnel reattaches for up to 30 seconds before it detaches.
- **Forward what opens.** A port a process opens in a Workspace is forwarded to the host, under
  its `portsAttributes`, TCP and UDP.
- **Keep forwards.** A `brood daemon`, started on demand, keeps the forwards while `brood` is gone.
- **Clean up.** Placing a new Brood Server removes the folders of others no server uses.

## Existing behaviour

- A Session takes one client at a time, and an attach takes it over
  (API-sessions-outlive-their-client). `crates/brood-client/tests/sessions.rs` and the CLI's tests
  in `crates/brood-cli/src/session.rs` pin this. An attach that writes keeps doing so; watchers
  are new.
- A broken tunnel detaches at once with status 1. The test of a lost tunnel in `session.rs` pins
  this, and changes: it detaches only after 30 seconds without a reattach.
- Ctrl-P Ctrl-Q detaches. This stays the default.
- `forwardPorts` is forwarded TCP to the same host port, and `portsAttributes` is refused
  (API-ports-forwarded-through-tunnel). The tests of `brood-devcontainer` refuse it today; they
  change to parse it.
- `brood forward` and `brood serve` hold forwards; with a daemon running, they leave them to it.
- Old folders under `/opt/brood/` stay.

## Goals served

- G-17, G-18, G-19, G-20, G-21, G-22 (new).
- G-12, G-15, and Q-1 and Q-5: no port in the container, and the daemon listens on loopback only.

## User stories

1. As a developer, I want to end a hung Session by its id, so that I need not attach to it.
2. As a team member, I want to watch an agent's terminal while it works, so that I see what it
   does without disturbing it.
3. As a shell user, I want my own detach keys, so that Ctrl-P reaches my shell's history.
4. As a developer on a flaky network, I want brood to reattach on its own, so that a blip does not
   throw me out.
5. As a developer, I want a server an agent starts to be reachable on my host, so that I can open
   it in my browser.
6. As a developer, I want `portsAttributes` to label and silence ports, so that the definition of
   my project works in Brood as in VS Code.
7. As a developer, I want UDP ports forwarded, so that a DNS or game server in the Workspace works.
8. As a developer, I want forwards to stay when I close my terminal, so that the browser tab I
   opened keeps working.
9. As a developer, I want old server binaries cleaned up, so that a long-lived Workspace does not
   collect them.

## Implementation decisions

- Sessions follow API-sessions-with-watchers. New calls end a Session by its id, and an attach
  carries whether it writes or watches. The list counts watchers. The protocol rises.
- The CLI's loops in `brood-cli` gain the reattach, which opens a new tunnel and attaches to the
  same Session again with a growing pause. It also gains the detach keys parsed from `docker`'s
  format.
- Ports follow API-ports-found-and-forwarded. `brood-devcontainer` parses `portsAttributes` and
  `otherPortsAttributes` into the model, and the label records them. The Brood Server streams the
  ports it finds in `/proc/net` and relays UDP datagrams. The holder of `brood-client` serves found
  ports and UDP, and chooses a host port.
- The daemon follows ARC-host-daemon-holds-forwards. It is a mode of `brood`, with a socket and a
  lock in the user's runtime directory, and it holds forwards through the existing holder.
- Pruning runs as root through the Backend after a placement. It removes the folders under
  `/opt/brood/` that no `brood-server serve` process runs from.

## Testing decisions

- Sessions: the in-process pattern of `crates/brood-client/tests/sessions.rs`, and the CLI's loops
  over an in-process server as `crates/brood-cli/src/session.rs` tests them.
- Ports: in-process tests with a listener and a UDP echo the test opens; `brood-devcontainer`'s
  unit tests for the attributes.
- The daemon: tests of its socket, lock, and status over a fake Backend.
- Engine tests in `crates/brood-cli/tests/`:
  - watching and `brood kill`;
  - a found port after `brood up` ended;
  - the pruning of an old folder.
  The Podman and Kiri checklists take the port and daemon tests.

## Out of scope

- Several clients that write at once.
- Forwarding to another host than the container, and opening a browser.
- A daemon that starts at login, or a service of the system.

## ADR impact

New, proposed with this plan, and accepted by the maintainer on 2026-12-06. Each status line flips
with the tests that cite it: an accepted ADR no test cites fails the traceability check.
- API-sessions-with-watchers, superseding API-sessions-outlive-their-client; it flips in ticket 01;
- API-ports-found-and-forwarded, superseding API-ports-forwarded-through-tunnel; ticket 04;
- ARC-host-daemon-holds-forwards; ticket 06.

Binding:
- API-server-relay-and-stop-byte;
- SEC-server-placed-by-digest, whose follow-up the pruning takes up within its clauses;
- API-devcontainer-json-subset-with-features, whose subset grows by the superseding ports ADR, as
  its clause 6 asks;
- API-ui-through-local-http-api;
- ARC-crates-with-local-api;
- OPS-agents-work-tickets-in-parallel.
