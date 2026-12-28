# API-ui-through-local-http-api: Every UI drives Brood through a local HTTP and WebSocket API, the web UI being one client of it

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** every UI of Brood, the command `brood serve`, and the crate that serves the API

## Context

A UI shows every Workspace and drives each as the CLI does (G-36): a list with live state, a
terminal, starting a Workspace, Sessions, Claude Code, and the files. The maintainer chose a web
UI that `brood` serves, and keeps the freedom to change the UI's technology at any time, to a
desktop app, a mobile app, or a terminal UI.

Forces:

- **No Node.js.** The specification's constraints allow no Node.js on the host, so the web UI
  has no build step of the JavaScript ecosystem.
- **What a UI reaches.** Whoever reaches such a server drives the container engine, which is root on
  the host, and the logins the Workspaces share
  ([SEC-logins-host-or-none-chosen](SEC-logins-host-or-none-chosen.md)).
- **A browser is the client.** Any page the user opens may send requests to the loopback, and a
  rebound DNS name may point at it.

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
- the crate that serves the API and its place in the crate graph, which
  [ARC-crates-with-local-api](ARC-crates-with-local-api.md) decides.

## Latitude

- The HTTP library that serves the API, which needs no ADR.

## Alternatives considered

- **gRPC-Web or Connect on the existing Protocol Buffers** — typed clients, but streams in a
  browser are limited, and every client needs generated code.
- **A UI that links `brood-core` directly**, as a desktop app can — the fastest start, but the
  next UI technology would start from nothing, and an app never reaches it.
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

## Enforcement

These tests cite this ADR with a `Verifies:` marker:

- `crates/brood-api/tests/api.rs` calls every endpoint without the token, from a foreign
  `Origin`, and with a foreign `Host`, and expects 401. It checks that the server listens on the
  loopback address alone.
- `crates/brood-api/tests/engine.rs` opens a terminal of a real Workspace through the API.
- `crates/brood-api/tests/phases.rs` finds each phase of a start in the table of `docs/API.md`
  and named in the UI.
- `crates/brood-api/tests/page/mod.rs` drives the web UI in a browser against a fake engine. Its
  start form shows what the API says of a source and waits for that answer. A start submitted
  again goes by the last submit. Its menu names the version of `brood serve`.
- The unit tests of `brood serve` in `crates/brood-cli/src/main.rs` listen on the loopback at the
  port of the last start, and at another where that is taken. They also listen where the kept port
  cannot be read or written. A port the user gives that is taken is refused (clause 4).

**Not mechanically decidable:** that a UI uses only endpoints `docs/API.md` describes (clauses 1
and 3). The review of each change to a UI or to the API checks it.
