# The local API of `brood serve`

Every UI of Brood drives the Workspaces through this API, and nothing else
([API-ui-through-local-http-api](adr/API-ui-through-local-http-api.md)). The web UI that
`brood serve` ships is one client of it; a script with `curl`, an app, or another UI can be
another. A change of the API changes this file in the same change.

## Starting the server

```console
$ brood serve --port 8417
brood serve: open http://127.0.0.1:8417/?token=3f9c…e21a
```

- The server listens on `127.0.0.1` alone. Without `--port`, the system picks a free port.
- Each start makes a new token of 128 random bits, as 32 hexadecimal digits.
- The server runs until it is stopped.

## Authentication

Every request, and every WebSocket, carries the token in one of three ways:

| Way | Form | For |
|-----|------|-----|
| Header | `Authorization: Bearer <token>` | scripts and other clients |
| Query parameter | `?token=<token>` | the first page a browser opens |
| Cookie | `brood_token_<port>=<token>` | the web UI's own requests; `GET /` with the token sets it (`HttpOnly`, `SameSite=Strict`); the port in its name keeps two servers on one host apart |

A request gets `401`, whatever its path, when:

- it carries no token, or another one;
- its `Origin` header names another origin than `http://127.0.0.1:<port>` or
  `http://localhost:<port>`;
- its `Host` header is not `127.0.0.1:<port>` or `localhost:<port>`, as from a name rebound to the
  loopback address.

A request without an `Origin` header, such as one of `curl`, passes on its token and host.

Every response forbids being framed by another page (`Content-Security-Policy: frame-ancestors
'none'`, `X-Frame-Options: DENY`) and sends no referrer (`Referrer-Policy: no-referrer`).

## Errors

An endpoint that fails answers with a status of `4xx` or `5xx` and a JSON body, a `401`
included:

```json
{ "error": "no Workspace is named 'gamma'; `brood ls` lists them" }
```

One exception: a plain `GET` on a stream's path, without a WebSocket upgrade, gets the HTTP
library's own plain-text refusal.

## Endpoints

### `GET /api/v1/workspaces`

Every Workspace, sorted by name.

```console
$ curl -H "Authorization: Bearer $TOKEN" http://127.0.0.1:8417/api/v1/workspaces
```

```json
[
  { "name": "brood", "source": "/home/me/src/brood", "state": "running", "container": "3f2a9c81d0e4…" },
  { "name": "hello", "source": "https://github.com/team/hello.git", "state": "exited", "container": "9be0…" }
]
```

| Field | Meaning |
|-------|---------|
| `name` | The Workspace's name, which every other endpoint takes. |
| `source` | The local folder, or the Git URL of a clone in the volume `dc-projects`. |
| `state` | The engine's state of its container: `running`, `exited`, `created`, `paused`, and so on. |
| `container` | The id of its container. |

Status `502` with an error says the container engine could not be reached.

## Streams

The streams are WebSockets on the same port, with the same token.

### `GET /api/v1/events`

The Workspaces, as they change. The server sends the whole list first, then again each time a
Workspace appears, goes, or changes its state. It asks the engine once a second, so a change
arrives within about a second.

Server to client, text messages:

```json
{ "workspaces": [ { "name": "brood", "source": "…", "state": "running", "container": "…" } ] }
```

```json
{ "error": "the container engine failed: …" }
```

The client sends nothing; the server ignores what it sends. Closing the socket ends the stream.

### `GET /api/v1/workspaces/{name}/terminal?rows=<rows>&cols=<cols>`

An interactive terminal: the login shell of the Workspace's user, on a pseudo-terminal of the
size given (24 by 80 where none is given). The Workspace must be running.

Before the upgrade, the server refuses:

| Status | Why |
|--------|-----|
| `404` | No Workspace has the name. |
| `409` | The Workspace is not running. |
| `502` | The container engine could not be reached. |

Once open:

| Direction | Message | Meaning |
|-----------|---------|---------|
| client → server | binary | Bytes typed into the terminal. |
| client → server | text `{"resize":{"rows":40,"cols":120}}` | The terminal's new size. |
| server → client | binary | Bytes the terminal printed. |
| server → client | text `{"exit":{"code":0,"signal":0}}` | The shell ended, with its exit code or the signal that ended it; the server then closes. |
| server → client | text `{"error":"…"}` | The terminal could not open; the server then closes. |

Closing the socket hangs up the shell, as closing a terminal window does.

## The web UI

`GET /` serves the web UI, and with it `/app.js`, `/style.css`, and the vendored scripts under
`/vendor/`. It is plain HTML and JavaScript without a build step. It uses the endpoints and
streams above, and nothing else.
