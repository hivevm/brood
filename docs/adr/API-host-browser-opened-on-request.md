# API-host-browser-opened-on-request: Brood opens the host's browser where a port or a program asks, for http and https alone

- **Status:** 🟢 accepted
- **Date:** 2026-12-08
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/src/opener.rs`, `crates/brood-api/`, `crates/brood-cli/`, the brood daemon, and the commands `brood task` and `brood launch`

## Context

In VS Code, a port whose `onAutoForward` is `openBrowser` or `openPreview` opens in the host's
browser once it is forwarded. A launch configuration opens it too, once its program's output names
an address. G-27 asks both of Brood. The daemon serves the ports
([API-forwards-held-by-one-daemon](API-forwards-held-by-one-daemon.md)), and
[API-vscode-runs-with-aliases §5](API-vscode-runs-with-aliases.md) decides when a program's output
asks.

Forces:

- **Trust.** A URL Brood opens can come from a repository's files or from what a program in the
  Workspace prints. Neither is trusted beyond its Workspace (*Threats & Forbidden Actions* of the
  specification).
- **A page cannot open a window by itself.** A browser allows it only on a click, and a port may
  start while no page is open.

## Decision

We will open a URL on the host with the user's own browser where a port's attributes or a launch
configuration ask. We will refuse every scheme but `http` and `https`.

1. **The opener.** Brood opens a URL on the host with the program `BROWSER` names, where it is set.
   Otherwise it uses `xdg-open` on Linux and `open` on macOS.
   - The program starts detached.
   - A program that is missing or fails is named once in the log of the process that called it.
     Nothing else fails.
   - Brood opens only a URL of `http` or `https`, without a space. Brood must refuse any other by
     name, since a URL can come from a repository's files or from what a program prints.
2. **`onAutoForward`.** Once the daemon serves a port whose attributes say `openBrowser` or
   `openPreview`, it opens `http://localhost:<host port>`. It opens `https://` where the port's
   `protocol` is `https`.
   - It does so once per port while the container runs, across the tunnels it opens to it. It does
     so again after the daemon itself restarts.
   - `openPreview` opens the browser too, since Brood has no preview of its own.
   - A UDP port opens nothing.

**Out of scope:**

- a preview inside the web UI;
- a browser on another host than the one the daemon runs on.

## Latitude

None.

## Alternatives considered

- **Open the browser from the web UI** — a page opens a window only on a click; a port that starts
  later would open nothing.
- **Open each forward** — a database or a debugger's port would open a tab nobody wants. The
  attributes decide.

## Sources / Prior art

- Dev Container JSON reference, `portsAttributes`, `otherPortsAttributes`, and `onAutoForward` —
  <https://containers.dev/implementors/json_reference/#port-attributes>.
- The `BROWSER` variable, as `xdg-utils` and Python's `webbrowser` read it. This source was carried
  over from an earlier decision and not opened again.

## Consequences

- Positive: a Workspace's application opens on the host as it does in VS Code.
- Negative / trade-offs: the daemon opens the browser of the session it started in. A daemon started
  from a terminal without a display opens nothing, and names it once.
- Follow-ups: none.

## Enforcement

Tests cite this ADR with a `Verifies:` marker. A test of `brood-core`
(`crates/brood-core/src/opener.rs`) runs the program `BROWSER` names, and refuses a URL of another
scheme (clause 1). A test of `brood-api` (`crates/brood-api/tests/api.rs`) calls the opener once for
a port with `openBrowser`, and not for one with `notify` (clause 2).
