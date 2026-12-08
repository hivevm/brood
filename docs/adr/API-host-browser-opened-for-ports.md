# API-host-browser-opened-for-ports: Brood opens the host's browser where a port's attributes ask, reads appPort as a forwarded port, and links each forward in the web UI

- **Status:** ⚪ superseded by API-daemon-holds-ports-both-ways
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-api/`, `crates/brood-client/src/forward.rs`, the web UI

## Context

A Workspace's web application is reached from the host's browser: the brood daemon serves each
port on the host's `127.0.0.1` at the same number
([API-forwards-held-by-daemon](API-forwards-held-by-daemon.md)). VS Code goes one step further. A
port whose `onAutoForward` is `openBrowser` or `openPreview` opens in the host's browser once it is
forwarded. When a forwarded port's attributes ask to open a browser, the system opens the URL in
the host's browser (G-27).

`appPort` is the older way to name a port the host reaches. The specification publishes it on the
host. A Definition that names it starts in VS Code, and the maintainer asked that Brood read it
like `forwardPorts`.

A user of the web UI reaches a forward at its address on the host.

A URL Brood opens can come from a repository's files or from what a program in the Workspace
prints. Neither is trusted beyond its Workspace (*Threats & Forbidden Actions* of the
specification).

## Decision

We will open the host's browser where a port's attributes ask, read `appPort` as forwarded
ports, and link each forward in the web UI.

1. **The opener.** Brood opens a URL on the host with the program `BROWSER` names, where it is
   set. Otherwise it uses `xdg-open` on Linux and `open` on macOS.
   - The program starts detached.
   - A program that is missing or fails is named once in the log of the process that called it,
     and nothing else fails.
   - Brood opens only a URL of `http` or `https`, without a space. Brood must refuse any other by
     name, since a URL can come from a repository's files or from what a program prints.
2. **`onAutoForward`.** Once the daemon serves a port whose attributes say `openBrowser` or
   `openPreview`, it opens `http://localhost:<host port>`, or `https://` where the port's
   `protocol` is `https`.
   - It does so once per port while the container runs, across the tunnels it opens to it, and
     again after the daemon itself restarts.
   - `openPreview` opens the browser too, since Brood has no preview of its own.
   - A UDP port opens nothing.
3. **`appPort`.** `appPort` is in the subset of
   [API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md).
   It is a port, a string of a port, a string `<host>:<container>`, or a list of these.
   - Each port is forwarded as one of `forwardPorts`.
   - A pair of two numbers serves the port in the container at the host port given, and refuses
     another one, as `requireLocalPort` does.
   - Brood must refuse two pairs of one host port.
   - The engine publishes nothing.
4. **The web UI.** Each forward the daemon serves over TCP is a link to its address on the host.
   It opens in a new tab.

**Out of scope:**

- a preview inside the web UI;
- a browser on another host than the one the daemon runs on.

## Latitude

None.

## Alternatives considered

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

These are the documents as known; the links were not opened again for this record.

- The Dev Container specification, `portsAttributes.onAutoForward` and `appPort` —
  <https://containers.dev/implementors/json_reference/>.
- The `BROWSER` variable, as `xdg-utils` and Python's `webbrowser` read it.

## Consequences

- Positive: a Workspace's application opens on the host as it does in VS Code.
- Positive: a Definition with `appPort` starts in Brood.
- Negative / trade-offs: the daemon opens the browser of the session it started in. A daemon
  started from a terminal without a display opens nothing, and names it once.

## Enforcement

Tests of `brood-devcontainer` in `src/brood.rs` read `appPort` in each form and refuse another.
A test of `brood-api` in `tests/api.rs` with the fake Backend finds the opener called once for a
port with `openBrowser` and not for one with `notify`. The same test finds a pair of `appPort`
served at its host port. A test of `brood-core` in `src/opener.rs` runs the program `BROWSER`
names, and refuses a URL of another scheme. Each cites this ADR with a `Verifies:` marker.

**Not mechanically decidable:** clause 4. The links of the UI are checked by the review of each
change to the web UI.
