# API-ui-through-local-http-api: Every UI drives Brood through a local HTTP and WebSocket API, the web UI being one client of it

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** every UI of Brood, the command `brood serve`, and the crate that serves the API

## Context

A UI shows every Workspace and drives each as the CLI does (G-10): a list with live state, a
terminal, starting a Workspace, Claude Code sessions, and the files. The maintainer chose a web
UI that `brood` serves, and wants to be free to change the UI's technology at any time, to a
desktop app, a mobile app, or a terminal UI. The project carries no Node.js
([API-brood-interprets-devcontainer-json](API-brood-interprets-devcontainer-json.md)).

Whoever reaches such a server drives the container engine, which is root on the host, and the
logins every Workspace shares
([SEC-claude-config-shared-by-default](SEC-claude-config-shared-by-default.md)).

## Decision

We will serve a documented local HTTP and WebSocket API from `brood serve`, and build every UI as
a client of that API alone.

1. **One API.** A UI must reach Workspaces only through the API. It must not link `brood-core` or
   `brood-client`, nor reach the engine or a Brood Server another way. Whatever a UI shows, the
   API offers to any other client.
2. **Transport.** Requests and answers are JSON over HTTP. Streams, such as a terminal, a
   process, or the state of the Workspaces, run over WebSocket.
3. **Documented.** `docs/API.md` must describe every endpoint and stream, its messages, and its
   errors. A change of the API changes that file in the same change.
4. **Local.** `brood serve` must listen on `127.0.0.1` alone, on a port the user gives or one the
   system picks.
5. **Token.** Each start of `brood serve` must make a new random token of at least 128 bits and
   print the UI's URL with it. Every request and every WebSocket must carry the token, or be
   refused with status 401 before anything else happens. A request whose `Origin` is not the
   server's own must be refused. So must a request whose `Host` is not `127.0.0.1:<port>` or
   `localhost:<port>`, which a rebound name sends.
6. **Web UI.** The web UI is plain HTML, CSS, and JavaScript modules, embedded in `brood` and
   served by `brood serve`, without a build step and without Node.js. A third-party script, such
   as a terminal emulator, is vendored as a file of a pinned release, with its checksum recorded
   beside it.

**Out of scope:**

- access from another machine, through a VPN or an app, with TLS and accounts;
- several users of one server;
- the crate that serves the API, which changes the crate graph of
  [ARC-crates-with-devcontainer-model](ARC-crates-with-devcontainer-model.md) and is decided in the
  UI's first ticket.

## Latitude

- The HTTP library that serves the API, which needs no ADR.

## Alternatives considered

- **gRPC-Web or Connect on the existing Protocol Buffers** — typed clients, but streams in a
  browser are limited, and every client needs generated code.
- **A UI that links `brood-core` directly**, as a desktop app could — the fastest start, but the
  next UI technology would start from nothing, and an app could never reach it.
- **A frontend in Rust compiled to WebAssembly** — one language, but a second toolchain, and the
  terminal still runs in JavaScript.
- **Listening on every address, with the token alone** — reachable over a VPN at once, but it puts
  the engine on the network without TLS.

## Sources / Prior art

- Jupyter's local server, which prints its URL with a token —
  <https://jupyter-server.readthedocs.io/en/latest/operators/security.html>.
- The WebSocket protocol, RFC 6455, and its `Origin` check —
  <https://www.rfc-editor.org/rfc/rfc6455#section-10.2>.
- xterm.js, a terminal emulator for the browser — <https://xtermjs.org/>.

## Consequences

- Positive: another UI, an app, or a script can drive Brood through the same API, tested once.
- Positive: the web UI needs no toolchain beyond Rust.
- Negative / trade-offs: the API is one more interface to keep stable and documented.
- Negative / trade-offs: plain JavaScript without a framework grows harder to structure as the UI
  grows.
- Follow-ups: remote access through a VPN or an app, with TLS and accounts.
- Follow-ups: the crate that serves the API, and its place in the crate graph.

## Enforcement

Tests of the serving crate call every endpoint without the token, from a foreign `Origin`, and
with a foreign `Host`, and expect 401. A test checks that the server listens on the loopback
address alone.
Each cites this ADR with a `Verifies:` marker.

**Not mechanically decidable:** that a UI uses only endpoints `docs/API.md` describes (clauses 1
and 3). The review of each change to a UI or to the API checks it.
