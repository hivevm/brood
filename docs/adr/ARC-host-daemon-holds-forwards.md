# ARC-host-daemon-holds-forwards: A brood daemon on the host holds the forwards of every running Workspace, started on demand

- **Status:** ⚪ superseded by [API-forwards-held-by-daemon](API-forwards-held-by-daemon.md)
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-cli/`, `crates/brood-api/`, `crates/brood-client/`, the commands `brood daemon`, `brood up`, `brood forward`, and `brood serve`

## Context

The forwards of a Workspace live in the process that holds them: `brood forward` or `brood
serve`. When it ends, its host ports close, although the Workspace and its Sessions run on
([API-sessions-with-watchers](API-sessions-with-watchers.md)). The maintainer asked on
2026-12-06 that the forwards outlive `brood` too (G-19), and chose a `brood daemon` started on
demand, with no service of the system installed.

## Decision

We will run one `brood daemon` per host user, started on demand, that holds the forwards of
every running Workspace.

1. **One per user.**
   - The daemon must listen on a Unix socket `daemon.sock` in `$XDG_RUNTIME_DIR/brood/`, or in
     `/tmp/brood-<uid>/` where that variable is unset.
   - The directory must belong to the user, with the mode `0700`. The daemon must refuse
     another, as the Brood Server refuses its own
     ([API-server-relay-and-stop-byte §2](API-server-relay-and-stop-byte.md)).
   - It must take an exclusive lock there before it listens, so that two starts end with one.
2. **Start.** `brood up` and `brood forward` must start the daemon where none answers on its
   socket, as a process of its own that outlives them. `brood daemon` starts it in the
   foreground.
3. **Work.** The daemon must find the running Workspaces by their labels every few seconds. It
   must hold the forwards of each, by
   [API-ports-found-and-forwarded](API-ports-found-and-forwarded.md), through the same holder that
   `brood forward` uses. It must close a Workspace's host ports when the Workspace stops.
4. **Host ports.** The daemon must listen only on the host's `127.0.0.1` for forwards, and on its
   Unix socket for its clients. It opens no other port.
5. **Clients.** `brood daemon status` and `brood serve` must read the daemon's forwards through
   its socket. `brood daemon stop` must end it, which closes every forward it holds.
6. **No system service.** Brood must not install a service of systemd, launchd, or any other
   service manager.

**Out of scope:** a daemon that starts at login; holding anything but forwards.

## Latitude

None.

## Alternatives considered

- **`brood forward --detach`, one process per Workspace** — one more process per Workspace, and
  nothing finds them all again.
- **A user service of systemd or launchd** — robust, but per platform, and it installs into the
  user's system, which the maintainer declined.
- **The Brood Server holds the forwards** — it lives in the container and cannot listen on the
  host.

## Sources / Prior art

- The XDG Base Directory Specification, `XDG_RUNTIME_DIR` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- VS Code Remote, whose forwards end with the window — the case this ADR goes past.

## Consequences

- Positive: a forward outlives the command that started it, and one process holds all of them.
- Negative / trade-offs:
  - A process of Brood runs on the host until it is stopped or the host restarts.
  - The daemon holds the engine's API, as `brood` does.
- Follow-ups: starting the daemon at login.

## Enforcement

Tests of `brood-cli` check:
- the socket directory's owner and mode, and its refusal;
- the lock that keeps one daemon;
- the start on demand;
- `daemon status` and `daemon stop` over a fake Backend.

An engine test forwards a Workspace's port after `brood up` ended. Each cites this ADR with a
`Verifies:` marker.
