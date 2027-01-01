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

- The server listens on `127.0.0.1` alone. Without `--port`, it takes the port of its last start,
  where that is free, else one the system picks. `--port 0` always asks the system.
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

A request body of more than 2 MiB is refused with `413`, except where an endpoint names another
limit.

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
  { "name": "brood", "source": "/home/me/src/brood", "state": "running", "container": "3f2a9c81d0e4…",
    "display": true, "logins": "host", "git": "host",
    "claudeData": "/home/me/.local/share/brood/claude/brood",
    "again": { "logins": "host", "git": "host", "display": true },
    "forwards": [
      { "port": 8000, "host_port": 8000, "label": "App", "protocol": "http", "found": false, "error": null },
      { "port": 5173, "host_port": 5174, "label": null, "protocol": null, "found": true, "error": null }
    ] },
  { "name": "hello", "source": "https://github.com/team/hello.git", "state": "exited", "container": "9be0…",
    "display": false, "logins": "none", "git": "work",
    "claudeData": "/home/me/.local/share/brood/claude/hello",
    "again": { "logins": "none", "git": "work" }, "forwards": [] }
]
```

| Field | Meaning |
|-------|---------|
| `name` | The Workspace's name, which every other endpoint takes. |
| `source` | The local folder, or the Git URL of a clone in the volume `dc-projects`. |
| `state` | The engine's state of its container: `running`, `exited`, `created`, `paused`, and so on. |
| `container` | The id of its container. |
| `display` | Whether its container was created with the host's display ([SEC-host-display-only-where-asked](adr/SEC-host-display-only-where-asked.md)). |
| `logins` | The logins its container was created with, as its label says: `host`, `none`, `host:claude`, or `host:gh`, or the text of an older Brood; null where it records none. |
| `git` | The choice of git its container was created with, as its label says: `host`, `none`, or a git profile's name, or other text, which a start refuses ([SEC-git-config-in-a-volume](adr/SEC-git-config-in-a-volume.md)); null where it records none. |
| `claudeData` | Its folder of Claude Code's data, as its label says; null for a container of an older Brood ([OPS-claude-data-kept-per-workspace](adr/OPS-claude-data-kept-per-workspace.md)). |
| `again` | The fields of a start (`logins`, `git`, `display`) that give a new container each choice this one kept, as a rebuild carries them over; a field is left out where the label records none or a text Brood cannot read. `display` is left out, too, for a container that does not say by its label `brood.from-url` where its source came from, since its image could have set the label of the display. A client whose rebuild finds the container gone starts the source with them ([API-workspace-rebuilt-from-its-definition](adr/API-workspace-rebuilt-from-its-definition.md)). |
| `forwards` | The ports `brood daemon` forwards, which `brood serve` starts and shows; empty where no daemon answers ([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)): those of its `forwardPorts`, and those a process in it listens on (`found`) unless `onAutoForward` is `ignore`. Each names the port in the Workspace, the `host_port` on `127.0.0.1` that serves it, the next free one where the same port is taken, `address` where an `appPort` exposes it on another address of the host, and its `label` and `protocol` from `portsAttributes`; `protocol` is `udp` for a UDP port. `error` names why a port stays closed, as a taken port with `requireLocalPort` ([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)). An entry with `"toHost": true` is a port of the host's loopback that the Workspace reaches as `localhost:<port>` ([SEC-host-ports-allowed-per-start](adr/SEC-host-ports-allowed-per-start.md)). |

Status `502` with an error says the container engine could not be reached.

The endpoints that act on a Workspace refuse before they reach it:

| Status | Why |
|--------|-----|
| `404` | No Workspace has the name. |
| `409` | The Workspace is not running. |
| `502` | The container engine, or the Brood Server in the Workspace, could not be reached, or failed. |

### `POST /api/v1/workspaces/{name}/claude`

Runs Claude Code headless with a prompt, in the Workspace's folder, through the login shell of
its user, and answers once it ended. Claude Code gets no input.

```json
{ "prompt": "Summarise the README", "args": ["--model", "sonnet"], "detach": false }
```

`args` is optional and goes to Claude Code after `-p <prompt>`. Either `prompt` or `open` is needed,
see below, and both together get `400`. A body that is no such JSON gets
`400` with an error. `detach` is optional too, see below. The answer:

```json
{ "session": 7, "stdout": "…", "stderr": "", "truncated": false, "exit": { "code": 0, "signal": 0 } }
```

Claude Code runs as a Session with the id `session`. When the request goes before it ended, as
when the page closes, it runs on, and the Workspace's Sessions list it.

Each of `stdout` and `stderr` keeps the first 4 MiB of what Claude Code printed; `truncated`
says that more was dropped. The request stays open until Claude Code ends, with no time limit.

With `"detach": true`, the server answers `{ "session": 7 }` as soon as the Session runs. The client
then reads it as it comes with `GET /api/v1/workspaces/{name}/process?session=7`, up to its exit. No
limit cuts the end of the output. A client that attaches late or reads slower than Claude Code
prints gets its last 1 MiB, and may find its first line cut
([API-chat-holds-one-restartable-claude](adr/API-chat-holds-one-restartable-claude.md)).

With `"open": true` and no `prompt`, the server starts `claude -p` with `args`, leaves its input
open, and answers `{ "session": 7 }` as soon as the Session runs. The client writes to it and reads
it over the same `.../process`, until it ends the Session
([API-chat-holds-one-restartable-claude](adr/API-chat-holds-one-restartable-claude.md)):

```json
{ "open": true, "args": ["--input-format", "stream-json", "--output-format", "stream-json", "--verbose"] }
```

Claude Code then takes one JSON object per line and answers with such lines, which Brood does not
read. The web UI's chat holds one open this way. It adds `--replay-user-messages`,
`--permission-prompt-tool stdio`, and `--thinking-display summarized` for the text of its thoughts.
Where its setting asks for suggestions, it adds `--prompt-suggestions`.

Claude Code runs from the login shell's `PATH`, or from `~/.local/bin/claude`, where its installer
puts it. An exit code of `127` says neither holds it: the Workspace lacks Claude Code.

### `GET /api/v1/workspaces/{name}/conversations`

The conversations with Claude Code of the Workspace's folder, the latest first, whoever started them
([API-conversations-listed-by-transcript](adr/API-conversations-listed-by-transcript.md)):

```json
{
  "conversations": [
    { "id": "fe486e47-…", "changed": 1797697904, "size": 12582912, "state": "running", "session": 4 }
  ],
  "unknown": null
}
```

`changed` is the time of the last change in seconds since the Unix epoch, and `size` the bytes of
the transcript. `state` is `running` where `claude agents --json` names the conversation, or a
Session resumes it, else `ended`. Where that command fails, each is `unknown`, and the field
`unknown` says why. `session` is the Session that runs it, or `null`. A Claude Code in another
container that shares the login is not seen. A folder whose converted name has more than 200
characters gets `501`.

### `GET /api/v1/workspaces/{name}/conversations/{id}?before=<position>&after=<position>`

Whole lines of the transcript of one conversation: at most 1 MiB of them, or one longer line:

```json
{ "start": 1048211, "end": 2096640, "size": 2096700, "lines": "{\"type\":\"user\",…}\n…" }
```

Without a position these are the last lines. `before` gives those before a position in bytes, and
`after` those after it. `start` and `end` say where the lines lie, and `size` how long the file is.
A line still being written is left out until it is whole. The lines are Claude Code's own, which
Brood does not parse: their format changes between its versions, and they hold the results of tools,
such as the content of files. An `id` that is no UUID, or both positions, get `400`. A conversation
the folder does not have gets `404`.

### `GET /api/v1/workspaces/{name}/files?path=<path>`

The entries of a folder in the Workspace, sorted by name. Without `path`, the Workspace's own
folder. A path is absolute and holds no `..`.

```json
{
  "path": "/workspaces/brood",
  "entries": [
    { "name": "README.md", "kind": "file", "size": 4211, "mode": 420, "modified": 1795900000 },
    { "name": "crates", "kind": "directory", "size": 4096, "mode": 493, "modified": 1795900000 }
  ]
}
```

`kind` is `file`, `directory`, `symlink`, or `other`; a link is listed as itself. `mode` holds
the permission bits, `modified` the seconds since the Unix epoch.

| Status | Why |
|--------|-----|
| `400` | The path is not absolute, holds `..`, or names a file. |
| `403` | The Workspace's user may not read it. |
| `404` | Nothing lies there. |

### `GET /api/v1/workspaces/{name}/file?path=<path>`

The content of a file, as `application/octet-stream`, up to 20 MiB. The server reads no more than
that, so a link to a large file or a device such as `/dev/zero` costs no more. Read-only: the API
writes no file but an upload. A file that holds a login gets `403`, whatever link or path leads to
it ([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)).
A Brood Server older than 0.7.0 cannot tell such a file, so each file of its Workspace gets
`502` until `brood restart-server`.

| Status | Why |
|--------|-----|
| `400` | No path, a path that is not absolute or holds `..`, or a folder. |
| `403` | The Workspace's user may not read it. |
| `404` | No file lies there. |
| `413` | The file is larger than 20 MiB. |

### `POST /api/v1/workspaces/{name}/uploads?name=<name>`

Writes the body, up to 20 MiB, as a new file under `.brood/uploads/` of the Workspace's folder, such
as a screenshot for Claude Code to read. The file is named by the milliseconds since the Unix epoch,
raised where another upload has them, a `-`, and the last part of `name`. Of that, letters, digits,
`.`, `-`, and `_` stay, every other character becomes `_`, leading dots go, and at most 100
characters are kept; `upload` stands where nothing is left. Beside the files lies a `.gitignore` of
`*`, written again on each upload, which keeps the folder out of git. The file and its folders
belong to the Workspace's user. Brood removes no upload.

```json
{ "path": "/workspaces/hello/.brood/uploads/1797580800000-screenshot.png", "size": 48213 }
```

| Status | Why |
|--------|-----|
| `201` | The file was written. |
| `403` | The Workspace's user may not write there. |
| `404` | No Workspace has the name. |
| `409` | The Workspace is not running. |
| `413` | The body is larger than 20 MiB. |
| `502` | The container engine, or the Brood Server in the Workspace, could not be reached, or failed. |

### `GET /api/v1/workspaces/{name}/run`

The tasks, launch configurations, compounds, and inputs of the Workspace's `.vscode`, each with the
inputs it asks ([API-vscode-runs-with-guessed-uri](adr/API-vscode-runs-with-guessed-uri.md)):

```json
{ "tasks": [ { "label": "ui:dev", "background": true, "runs": true, "inputs": [] } ],
  "launches": [ { "name": "Tauri dev", "type": "lldb", "runs": true, "inputs": [] } ],
  "compounds": [ { "name": "Both", "configurations": ["Tauri dev", "Web"], "inputs": [] } ],
  "inputs": [ { "id": "who", "description": "Who?", "default": "me", "options": [], "password": false } ] }
```

A task's `runs` is false for a type an extension of VS Code runs, such as `gradle`. A
configuration's `runs` is false for a type that needs a debugger, which runs its
`preLaunchTask` alone. A file
Brood cannot read answers `400` with its `error`.

### `POST /api/v1/workspaces/{name}/run`

Runs one of `task`, `launch`, or `compound`, after what it needs first, each as a process Session
that runs on. `inputs` answers the inputs it asks; an input left out takes its default, or the
request is refused naming it.

```json
{ "launch": "Example: metric tree", "inputs": { "who": "you" } }
```

```json
{ "sessions": [7], "opened": [], "notes": [], "log": "brood: running 'prep'\n…" }
```

The answer comes once what is needed first ran, such as a build. A client that closes its request
before ends that, and nothing runs after it. What a compound started by then gets `SIGTERM`; a
background task started by then runs on. The web UI stops a run this way until it is answered, and
then by the `kill` of its Sessions. A run that fails answers `error` and `log`, and in `sessions`
what a compound started before, which runs on.

`sessions` are the Sessions started, which the process socket opens. `opened` are the URLs opened
on the host, and `notes` what was not run. `log` holds what ran before, and the error's answer
holds it too.

### `GET /api/v1/usage`

What each running Workspace uses now, as the engine counts it
([API-workspace-usage](adr/API-workspace-usage.md)). The engine samples twice, about a second
apart, so the answer takes that long. The answer, by Workspace:

```json
[
  { "name": "alpha", "cpuPercent": 12.5, "memory": 268435456, "memoryLimit": 8589934592,
    "pids": 9, "netRx": 1024, "netTx": 2048, "blockRead": 0, "blockWrite": 4096 }
]
```

`cpuPercent` counts 100 for each CPU kept busy. `memory` leaves out the page cache the kernel may
drop. `memoryLimit` is the container's limit, or the engine's whole memory. A value the engine
does not report is `null`. A Workspace whose count failed carries `error` in place of the values.

### `GET /api/v1/workspaces/{name}/usage`

What the running Workspace uses now, as `GET /api/v1/usage` answers it, and what its Brood Server
reads in the container's cgroup:

```json
{ "name": "alpha", "cpuPercent": 12.5, "memory": 268435456, "memoryLimit": 8589934592,
  "pids": 9, "netRx": 1024, "netTx": 2048, "blockRead": 0, "blockWrite": 4096,
  "memoryPeak": 1073741824, "pidsPeak": 40, "cpuSeconds": 312.4, "cpuLimit": 1.5,
  "server": { "pid": 214, "memory": 8388608, "memoryPeak": 12582912, "cpuSeconds": 0.4 } }
```

`memoryPeak` and `pidsPeak` are the most at once since the container started; `cpuSeconds` the
CPU time it used; `cpuLimit` the CPUs `--cpus` allows it, `null` without a limit. `server` is
what the Brood Server itself uses of it, read from `/proc` in the container. Each is `null`
where the kernel does not offer it: under cgroup v1, with an older kernel, or where the container
shares the host's cgroup namespace. It refuses as the
terminal does: `404`, `409`, or `502`.

### `GET /api/v1/workspaces/{name}/storage`

What the container of the Workspace holds on the disk, measured when it is asked for
([API-container-storage-measured-on-demand](adr/API-container-storage-measured-on-demand.md)). The
Workspace may be stopped. The engine reads every file the container wrote, so the answer of a
large one may take a minute or more:

```json
{ "writable": 15784004812, "total": 17394617549 }
```

`writable` counts the bytes the container wrote, and `total` those together with its image, which
other containers may share. Neither counts volumes, bind mounts, or the logs the engine keeps. A
number the engine does not report is `null`. A name no Workspace has is answered with `404`, and
an engine that failed or took too long with `502`. Nothing else in the API measures a storage.

### `GET /api/v1/containers/{id}/storage`

The same of a container Brood did not start, by its id or its name. A Workspace, a helper, or a
container that is not there is answered with `404`.

### `POST /api/v1/containers/{id}/start`

Starts a container Brood did not start, by its id or its name. One that runs stays as it is. The
server answers once the engine is done, with the container:

```json
{ "id": "3f2a9c81d0e4…", "name": "db" }
```

A Workspace, a helper, or a container that is not there is answered with `404`, and an engine that
failed or took too long with `502`. The stream of the containers reports the new state. The web UI
asks before each of these three requests
([API-foreign-containers-started-stopped-removed](adr/API-foreign-containers-started-stopped-removed.md)).

### `POST /api/v1/containers/{id}/stop?remove=<bool>`

Stops such a container with the signal and the time to wait the engine has for it, and answers as
the start does. A stopped one stays as it is. The engine removes a container started with `--rm`
once it stops, and its anonymous volumes with it; its named volumes stay. Where `remove` is not
`true`, the server then answers `409` and leaves it running:

```json
{ "error": "the engine removes db once it stops; remove=true stops it all the same", "removes": true }
```

### `DELETE /api/v1/containers/{id}`

Removes such a container and keeps its volumes, anonymous ones included. It answers as the start
does. One that runs, is paused, or restarts is answered with `409` and stays; no parameter removes
it.

### `GET /api/v1/usage/brood`

What Brood's own processes on the host use: this `brood serve`, and the brood daemon where one
runs. Each reads from `/proc`:

```json
{ "serve": { "pid": 4711, "memory": 31457280, "memoryPeak": 41943040, "cpuSeconds": 2.5 },
  "daemon": { "pid": 4690, "memory": 12582912, "memoryPeak": 14680064, "cpuSeconds": 0.8 } }
```

`daemon` is `null` where none runs.

### `GET /api/v1/version`

The version of this `brood serve`, which the web UI's *About* shows:

```json
{ "version": "0.12.0" }
```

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

### `GET /api/v1/engine`

What the engine offers its containers
([API-engine-capacity-shown](adr/API-engine-capacity-shown.md)):

```json
{ "cpus": 24 }
```

`cpus` counts logical CPUs, as the engine does, and not cores. A `cpuPercent` of 100 is one of them.
It is `null` where the engine reports none. An engine that fails is answered with `502`.

### `GET /api/v1/settings`

The user's settings, which give options of `brood` and of this API their defaults
([API-settings-file-with-program-keys](adr/API-settings-file-with-program-keys.md)). The
[handbook](HANDBOOK.md#settings) tells what each one does.

```json
{ "settings": [
    { "key": "start.claude", "value": false, "from": "file", "topic": "claude" },
    { "key": "telemetry.otlp", "value": null, "from": "built-in", "topic": "telemetry" } ],
  "unknown": [], "telemetryIsOn": false }
```

`telemetryIsOn` says whether a collector is named, by a setting, a variable, or `--otlp`. Only then
a new container gets the variables of the settings `telemetry.*` and `claude.telemetry*`
([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)). `from` is
`built-in`, `file`, or the name of the variable of `brood serve` that wins over the file. Only
`telemetry.otlp` has such a variable: `OTEL_EXPORTER_OTLP_ENDPOINT`, or `OTEL_SDK_DISABLED`. An
option of `brood serve`, such as `--otlp`, wins over all and is not in the list. `topic` is the
topic the key belongs to, and the section of the web UI that shows it: `claude`, `github`, `git`,
`sources`, or `telemetry`. A change of one key leaves each key of another topic as it was.
`unknown` names keys of the file this version does not know. A file that cannot be read, or that
holds a value not allowed, gets `500` with its name and the key.

### `PATCH /api/v1/settings`

Changes the settings the body names, all or none, and answers as `GET` does. `null` takes a setting
back to its built-in value:

```json
{ "start.cloneInto": "/home/me/src", "start.claude": null }
```

`logins.trusted` is an object of sources and their logins, such as `{ "github.com/me/*": "host" }`,
and a change replaces it as a whole. So does one of `git.profiles`, an object of git profiles such
as `{ "work": { "name": "Me", "email": "me@example.com", "signingKey": "ssh-ed25519 AAAA…" } }`;
a change reaches a Workspace at its next start, when Brood writes its volume `brood-git-<name>`
anew, and none that runs. Only the file of a git profile that a container from before the volume
binds is written in the same change. An unknown key or a value not
allowed gets `400`, and nothing changes, as does a `git.default` that names no git profile. A
change that removes a git profile that `git.default` or a container's label names gets `409`
naming both, and one that cannot ask the engine which containers name it gets `502`
([SEC-git-config-in-a-volume](adr/SEC-git-config-in-a-volume.md)). Where the file holds
another
wrong value besides, the change is made, and the answer is `500` with the fault that is left. No
change waits for a new start of `brood serve`: it takes up one of `telemetry.*` within 10
seconds. Where `--otlp` or a variable names the collector, a change of `telemetry.otlp` has no
effect. No variable wins over another key.

### `GET /api/v1/telemetry`

Whether the export of `brood serve` to a collector is on, what named the collector, and how the last
export of each signal went
([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)):

```json
{ "isOn": true, "from": "file", "signals": {
    "metrics": { "state": "arrives", "url": "http://localhost:4318/v1/metrics", "arrived": 1797768000, "failed": null },
    "logs": { "state": "waiting", "url": "http://localhost:4318/v1/logs", "arrived": null, "failed": null },
    "traces": { "state": "fails", "url": "http://localhost:4318/v1/traces", "arrived": null,
      "failed": { "at": 1797768000, "reason": "<sentence>" } } } }
```

`from` is `--otlp`, the name of a variable, `file`, or `null` where the export is off. `state` is
`off` where the signal is not sent, also where its setting switches it off, `waiting` before its
first export, and `arrives` or `fails` by the last one. `url` names no user, password, or query.
Over `grpc`, each signal's `url` is the collector's base URL
([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)).
`arrived` and `at` are the seconds since 1970 of the last export that arrived and of the last one
that failed. The status begins anew with each collector.

### `GET /api/v1/usual-logins?url=<url>` or `?folder=<path>`

The logins a start without a choice gives a new Workspace of the Git URL, or of the local folder at
the absolute `path`. `trusted` names the trusted source that gives a Git URL's logins, else it is
`null`. Where `logins.gh` is `auto`, `byRemote` says which GitHub remote of the folder's repository
gives `gh`'s login, or that none was found; else it is `null`. Without an absolute folder, `auto`
withholds `gh`'s login and `byRemote` is `null`:

```json
{ "logins": "host:gh", "trusted": "github.com/me/*", "byRemote": null }
```

### `GET /api/v1/host/disks`

The file systems that hold the engine's data, with their size, what is used, and what is available
to a user without privileges, in bytes
([API-engine-capacity-shown](adr/API-engine-capacity-shown.md)):

```json
[
  {
    "path": "/data/docker",
    "total": 741335711744,
    "used": 623529115648,
    "available": 80073588736
  }
]
```

`path` is the folder of the engine that lies there. An engine that keeps its images in containerd's
store adds `/var/lib/containerd`, where that lies on another file system. The numbers are of the
whole file system, with whatever else lies on it.

Where `brood serve` runs in a container of the engine, it does not have the folder. It then reads
its own `/`, if that is an overlay that writes into the folder. A folder that cannot be read has
its `path` alone, such as that of an engine in a virtual machine, one that does not answer within
2 seconds, or one not read while 16 reads of folders have not answered yet. The list is empty for
an engine that is not reached through a local socket. An engine that fails is answered with `502`.

### `GET /api/v1/host/display`

Whether this host has a display to give a Workspace, read from the environment of `brood serve`
([SEC-host-display-only-where-asked](adr/SEC-host-display-only-where-asked.md)).
`reason` says why not:

```json
{ "available": false, "reason": "the host has neither a Wayland socket nor a local X11 display to give" }
```

A start with `display` is refused for the same reason. The web UI asks here before it removes a
container to create it anew with the display.

### `GET /api/v1/host/folders?path=<path>`

The folders inside one folder of the host, by their names alone, for a UI to offer them for a
start ([API-host-folders-listed-by-name](adr/API-host-folders-listed-by-name.md)). Without `path`
it lists the home of the user that runs `brood serve`:

```json
{ "path": "/home/me/src", "parent": "/home/me", "folders": [".cache", "app", "brood"] }
```

The names are sorted without regard to case. Hidden folders and links to folders are among them;
files are not. `parent` is null for `/`. A path with `..` is resolved, and `path` names the result.
The endpoint reads what the user of `brood serve` may read, and changes nothing.

The links in the folder have 2 seconds together to answer. One that does not, such as a link to a
network mount that hangs, is left out, and the answer does not say so. Among some 200 such links, a
link that would answer can be missing as well.

| Status | Why |
|--------|-----|
| `400` | The path is relative. |
| `403` | The user of `brood serve` may not read the folder. |
| `404` | Nothing is at the path, or no folder; or no `path` is given, and `HOME` names no absolute folder. |
| `500` | The folder could not be read for another reason. |
| `504` | The folder did not answer within 10 seconds, such as one on a network mount, or was not read, since 16 reads of folders had not answered yet. |

### `GET /api/v1/start/preview?source=<source>&into=<folder>`

What a start of `source` with `into` takes, as the start below decides it, without starting
anything. `into` is optional and means what it means in the start's request:

```json
{ "gitUrl": true, "into": "/home/me/src", "intoFromSetting": true, "name": "hello", "clonesTo": "/home/me/src/hello", "folder": null }
```

`gitUrl` says whether `source` is a Git URL: one with a scheme, such as `https://`, or one of the
form `user@host:path`. Any other source is a folder, `foo` included, as `brood up` takes it. `into`
is the host folder a Git URL is cloned into, or `null` for the volume `dc-projects` and for a
folder. It names the folder as the start records it, with its symbolic links resolved: where
`/home` is a link to `/var/home`, `/home/me/src` is `/var/home/me/src`. The folder is resolved
from its first component on, and a `..` after a link leads where the system follows it: where
`/home/me/x` is a link to `/data/x`, `/home/me/x/../new` is `/data/new`. A folder that does not
exist yet is named by its part that exists, resolved so, and the rest as written, a `..` in it
taken away with the name before it, since the start makes it there: `/home/me/new` is
`/var/home/me/new`. A relative folder, which a start refuses, is named by its text alone, without
a read of the host: its name is its last part as written. `intoFromSetting` says whether the
setting `start.cloneInto` gave `into`, which it does only where the query names no `into`.
`name` is the name of the Workspace: the repository's name for a Git URL, and for a folder its
name: for an absolute one the name of the folder its links lead to, for a relative one its last
part as written. It is `null` where the start would refuse the name.
`clonesTo` is the folder of the clone on the host, which the Workspace names as its source, or
`null` for a clone in the volume and for a folder. Where the setting gave `into` and the volume
holds the URL's clone already, the start keeps that clone, which the preview does not see.
`folder` is the folder a start of a local folder records as the Workspace's source, with its
symbolic links resolved and without a trailing slash, or `null` for a Git URL, for a relative
folder, and for one that is not there or is no folder. A request without `source` gets `400`,
and settings that cannot be read get `500`. A folder that does not
answer within 10 seconds, such as one on a network mount that hangs, gets `504`, with an `error`
that names the folder and the bound, as a start of it fails. Brood runs at most 16 reads of
folders at once, of the start, of this preview, of the listing of the host's folders, and of its
disks: a read counts from the start of its thread until it answers, also after it was given up.
With 16 such reads, the preview gets `504` at once, with an `error` that names the folder and says
that 16 reads of folders have not answered yet, until one of them answers.

### `GET /api/v1/start`

Starts a local folder or a Git URL as a Workspace, as `brood up` does, and reports each step as
it begins. The client sends one text message first:

```json
{ "source": "https://github.com/team/hello.git", "into": null, "claude": true, "gh": true, "allowHostCommand": false, "allowHostPaths": [], "allowHostEnv": [], "allowExposure": false, "allowHostPorts": false, "logins": null, "display": false }
```

`source` is a Git URL or an absolute folder on the host; `into` is optional, an absolute host
folder to clone a Git URL into, in place of the volume `dc-projects`. Where it is left out or
`null`, the setting `start.cloneInto` holds, and an empty text means the volume. `claude` is
optional, and the setting `start.claude` holds where it is left out: with it, the start installs
Claude Code where the Workspace's user lacks it, from the host's copy of Anthropic's release
([OPS-programs-current-from-host-copies](adr/OPS-programs-current-from-host-copies.md)). `gh` is
the same for `gh`, with the setting `start.gh`.
Neither changes which logins the Workspace gets.
`allowHostCommand` is optional and false where left out: only with it does a Git URL's
`initializeCommand` run on the host
([SEC-lifecycle-and-host-commands](adr/SEC-lifecycle-and-host-commands.md)). `hostCommand` in its
place allows one command alone, by the text with which a refusal named it. Where the definition has
another by then, the start is refused with that one. `allowHostPaths` and
`allowHostEnv` are optional lists: the paths of the host that a Git URL's Definition may mount, and
the variables that it may read, for a new container or in the commands of one that exists
([SEC-host-access-asked-each-start](adr/SEC-host-access-asked-each-start.md)).
`allowExposure` is optional and false where left out: only with it does a Git URL's Definition
expose an `appPort` on the host address it names, such as `0.0.0.0`; without it, the port is
served on `127.0.0.1` ([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)).
`allowHostPorts` is optional and false where left out: only with it does a Git URL's Workspace
reach the ports of the host's loopback that its Definition's `customizations.brood.hostPorts`
names, all of them. Without it, the start of a new container whose Definition names such ports is
refused, and so is the start of an existing one whose label `brood.host-ports` holds them
([SEC-host-ports-allowed-per-start](adr/SEC-host-ports-allowed-per-start.md)).
`logins` is optional:
`host` or `none` for a new Workspace. With `:claude` or `:gh` behind `host`, as in `host:gh`, only
that program gets the host's login. Brood keeps no profiles: a choice that names one is refused,
and the refusal says so ([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)).
Where it is left out or `null`, a local folder gets what the settings `logins.claude` and
`logins.gh` say. A Git URL gets what a trusted source of `logins.trusted` gives, else none.
`"shareLogins": true` is the same as `"logins": "host"`, and is refused beside another choice of
`logins`, as `brood up` refuses it
([ARC-start-removal-steps-shared §6](adr/ARC-start-removal-steps-shared.md)).
`git` is optional: `host` for a read-only copy of the host's git configuration, `none`, or the name
of a git profile of `git.profiles`, in the Workspace's volume `brood-git-<name>`
([SEC-git-config-in-a-volume](adr/SEC-git-config-in-a-volume.md)). A volume of that name without
the label `brood.source` refuses the start, but with `none`. Where it is left out, the
setting `git.default` chooses. A name of no git profile is refused by its name. A rebuild without
it keeps the old container's, and one whose git profile is gone is refused.
`display` is optional and false where left out: with it, a new container shows its windows on the
host's display ([SEC-host-display-only-where-asked](adr/SEC-host-display-only-where-asked.md)). A
relative path is refused, since the server runs in no folder the client knows. A first message
that is no such request gets an error. The server then sends text messages:

| Message | Meaning |
|---------|---------|
| `{"phase":"cloning","detail":"<url>"}` | Cloning the URL, or finding the clone made before. |
| `{"phase":"reading-definition","detail":null}` | Reading the Definition of a clone in the volume. |
| `{"phase":"pulling","detail":"<image>"}` | Pulling the image; quick where the engine holds it already. |
| `{"phase":"building","detail":"<dockerfile>"}` | Building the image from the Dockerfile, which the engine lacked under the tag of its inputs. |
| `{"phase":"fetching-feature","detail":"<reference>"}` | Resolving a Feature's digest, and fetching it where Brood lacks it. |
| `{"phase":"installing-feature","detail":"<repository>@<digest>, …"}` | Installing the Features, in their order, into the derived image, which the engine lacked. |
| `{"phase":"host-network","detail":"<sentence>"}` | The Workspace shares the host's network, by `--network host` in `runArgs`. |
| `{"phase":"host-requirements","detail":"<sentence>"}` | The engine offers fewer CPUs or less memory than `hostRequirements` asks; the Workspace starts all the same. |
| `{"phase":"logins-withheld","detail":"<sentence>"}` | The new Workspace gets no login of Claude Code or `gh`; the sentence says why, where a trusted source matches. |
| `{"phase":"logins-trusted","detail":"<sentence>"}` | The new Workspace gets the logins of the [trusted source](HANDBOOK.md#trusted-sources) named. |
| `{"phase":"logins-by-remote","detail":"<sentence>"}` | `logins.gh` is `auto`: the sentence names the GitHub remote of the local folder's repository that gives the new Workspace `gh`'s login, or says that none was found. |
| `{"phase":"logins-replaced","detail":"<sentence>"}` | A mount of the Definition is left out, since it is a login's folder or lies at a login's place; the sentence says what lies there now. One for each such mount. |
| `{"phase":"logins-missing","detail":"<sentence>"}` | The host holds no login of Claude Code, of `gh`, or of both, that the Workspace gets; sign in on the host or inside the Workspace. It comes after `starting`. |
| `{"phase":"claude-login-withheld","detail":"<sentence>"}` | The new Workspace gets no login of Claude Code, though the start asked for it: its remote user is root, which under a rootful engine would write the host's Claude Code folder as the host's root. A `remoteUser` other than root in the Definition, and a rebuild that asks for the host's logins, give the login ([OPS-claude-data-kept-per-workspace §4](adr/OPS-claude-data-kept-per-workspace.md)). |
| `{"phase":"claude-data-kept","detail":"<sentence>"}` | The new container takes up the folder of Claude Code's data, or the volume `brood-claude-<name>` of a Workspace without Claude Code's login, that a container before it of the same name and source left, by a rebuild or a removal that kept it, and names it ([OPS-claude-data-kept-per-workspace](adr/OPS-claude-data-kept-per-workspace.md)). |
| `{"phase":"claude-data","detail":"<sentence>"}` | Where the new Workspace keeps Claude Code's data. With Claude Code's login, the sentence names the folder of its own data, and that the login, the base, and the settings come from the host, the settings read-only. Without it, the sentence names the Workspace's volume, and that none of them comes from the host. |
| `{"phase":"claude-data-shared","detail":"<sentence>"}` | Entries at the top of the host's Claude Code folder that Brood does not know, which the new Workspace reads read-only. |
| `{"phase":"features-replaced","detail":"<sentence>"}` | A Feature of the Definition is left out, since Brood brings `gh` or Claude Code itself; the sentence names its options. One for each ([OPS-programs-current-from-host-copies](adr/OPS-programs-current-from-host-copies.md)). |
| `{"phase":"loading-gh","detail":null}` | Loading the latest release of `gh` on the host, which had no copy of it. |
| `{"phase":"installing-gh","detail":"<sentence>"}` | Installing `gh`, which the Workspace lacked. `detail` is `null`, or says why the host's copy was not checked for a newer version. |
| `{"phase":"gh-missing","detail":"<sentence>"}` | The Workspace has no `gh`, though the start was to install it; the sentence says why. The start goes on. |
| `{"phase":"not-applied","detail":"<sentence>"}` | Something Brood accepts and does not apply: what a Feature asks for, such as `capAdd`; a property such as `shutdownAction`; a mount's relabel option, such as `z`; a `--security-opt` of `runArgs`; a mount of the engine's socket; or IDs the remote user keeps. |
| `{"phase":"creating","detail":null}` | Creating the container. |
| `{"phase":"selinux-off","detail":"<sentence>"}` | The new container binds a host path under an engine that confines by SELinux, and runs with `label=disable`, without SELinux separation from the host ([SEC-selinux-off-and-no-relabel](adr/SEC-selinux-off-and-no-relabel.md)). |
| `{"phase":"starting","detail":null}` | Starting the container. |
| `{"phase":"giving-clone","detail":null}` | Giving a clone in the volume to the Workspace's user. |
| `{"phase":"placing","detail":null}` | Placing the Brood Server and opening its tunnel. |
| `{"phase":"loading-claude","detail":null}` | Loading the current release of Claude Code on the host, which had no copy of it. |
| `{"phase":"installing-claude","detail":null}` | Installing Claude Code, which the Workspace lacked, or which it had in an older version than the host's copy ([OPS-programs-current-from-host-copies §2](adr/OPS-programs-current-from-host-copies.md)). `detail` is a sentence where the host's copy was not checked for a newer version, and where Anthropic's installer runs in the Workspace instead; the second follows the first where the copy did not install. |
| `{"phase":"claude-brought-up","detail":"Claude Code 2.1.0 → 2.1.352"}` | The host's copy went over an older Claude Code, and answers with its version now; `detail` names both. |
| `{"phase":"claude-kept","detail":"<sentence>"}` | The Workspace keeps the Claude Code it has, since Brood cannot read its version, has no copy to compare it with, or the copy did not replace it, or another Claude Code stands first on `PATH` after the install; the sentence says why. A Claude Code of the copy's version or newer stays without this phase. The start goes on. |
| `{"phase":"running-command","detail":"<property> [<entry>]"}` | Running a lifecycle command; `initializeCommand` on the host, before `creating` or `starting`. |
| `{"phase":"output","detail":"<text>"}` | Output of the build or of the lifecycle command running, as it comes. |
| `{"done":{"name":..,"source":..,"container":..,"folder":..,"user":..,"outcome":..,"claude":{..}}}` | The Workspace runs. `outcome` is `created`, `started`, or `running`. `claude` is `{"state":"present"}`, `installed`, `skipped`, or `{"state":"unavailable","reason":"…"}`. |
| `{"error":"…"}` | The start was refused or failed, with the reason, such as git's own. |
| `{"error":"…","hostCommand":"\"make env\""}` | The start was refused for the `initializeCommand` of a Git URL's Definition. `hostCommand` is the command on one line, a string, an array, or an object as in the Definition. Its variables are filled in, so it may hold the value of one. |
| `{"error":"…","exposure":["0.0.0.0:4320"]}` | The start was refused because the existing container of a Git URL exposes its ports on these host addresses, and the request lacks `allowExposure` ([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)). |
| `{"error":"…","hostPorts":[9222]}` | The start was refused because a Git URL's Workspace reaches these ports of the host's loopback, and the request lacks `allowHostPorts`: a new container's Definition names them, or an existing container's label holds them ([SEC-host-ports-allowed-per-start](adr/SEC-host-ports-allowed-per-start.md)). The same request with `allowHostPorts` starts it. A refusal for a port the Definition no longer names carries no `hostPorts`, since only a new container drops it. |
| `{"error":"…","hostAccess":{"paths":[{"path":"/home/me/.ssh","writable":true}],"env":["EDITOR"]}}` | The start was refused for what the Definition of a Git URL reaches of the host: each path and each variable that the request does not allow. No variable carries its value. |
| `{"error":"…","logins":["claude","gh"]}` | The start was refused, since the Definition reaches a login of the host that the Workspace does not get, by a variable such as `GH_TOKEN` ([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)). A mount that reaches a login is refused as one of the home, without `logins`. `logins` names each such program, `claude` or `gh`, in that order. A client tells this refusal by the field, not by the words of `error`. |

The server closes after `done` or `error`. Phases that do not apply are left out: a Workspace that
runs already reports only `placing`, `loading-claude` and `installing-claude` where it lacks Claude
Code or has an older one, `claude-brought-up`, `claude-kept`, and what its Definition holds that
Brood does not apply, such as `shutdownAction`, as `not-applied`. A start goes on to its end when
the client closes the socket early, so that no container is left half made. Several starts may run
at once, each on a socket of its own. Loading Claude Code, and each install, end within 15 minutes;
past that, the next way is tried, and without one it is `unavailable`.

### `GET /api/v1/workspaces/{name}/terminal?rows=<rows>&cols=<cols>&claude=<bool>&remoteControl=<bool>&resume=<id>&fork=<bool>&model=<model>&effort=<effort>&permissionMode=<mode>&session=<id>&watch=<bool>`

An interactive terminal: the login shell of the Workspace's user in the Workspace's folder, on a
pseudo-terminal of the size given (24 by 80 where none is given). With `claude=true`, the login
shell runs Claude Code in place of an interactive shell: with `--remote-control` where
`remoteControl=true`, and with `--resume <id>` where `resume` names a conversation, such as the
`session_id` of a headless answer. With both, `--fork-session` is added: Claude Code goes on in a
copy, since two that write one conversation lose messages. `fork=false` leaves that out, for a
client that knows of no other process on the conversation. `model`, `effort`, and `permissionMode`
become `--model`, `--effort`, and `--permission-mode`. One of these four values that is empty or
starts with `-` is refused with `400`; without `claude=true`, or with `session`, they are ignored.
With `session=<id>`, the socket attaches to that terminal Session instead, takes it over from the
client that writes to it, and receives what it kept first. With `watch=true` as well, it watches the
Session: it receives the same output, its input and resizes are ignored, and it takes nothing over.
A watcher that reads slower than the Session writes is closed. The Workspace must be running.

Before the upgrade, the server refuses:

| Status | Why |
|--------|-----|
| `400` | With `claude=true`, `resume`, `model`, `effort`, or `permissionMode` is empty or starts with `-`. |
| `404` | No Workspace has the name. |
| `409` | The Workspace is not running. |
| `502` | The container engine could not be reached. |

Once open:

| Direction | Message | Meaning |
|-----------|---------|---------|
| client → server | binary | Bytes typed into the terminal. |
| client → server | text `{"resize":{"rows":40,"cols":120}}` | The terminal's new size. |
| server → client | text `{"session":1}` | The id of the terminal's Session; the first message. |
| server → client | binary | Bytes the terminal printed. |
| server → client | text `{"exit":{"code":0,"signal":0}}` | The shell, or Claude Code, ended with its exit code or the signal that ended it; the server then closes. |
| server → client | text `{"error":"…"}` | The terminal could not open; the server then closes. |
| server → client | text `{"taken_over":true}` | Another client attached to the Session, which runs on there; the server then closes. |

The terminal is a Session of the Brood Server. Closing the socket detaches from it, and the shell
runs on until it ends
([API-sessions-resume-where-stopped](adr/API-sessions-resume-where-stopped.md)).

### `DELETE /api/v1/workspaces/{name}?force=<bool>&claudeData=<keep|remove>`

Removes the Workspace's container with all it runs. Its clone or host folder stays. Its volume
`brood-git-<name>` of git's configuration goes after it, where it bears the label `brood.source`
([SEC-git-config-in-a-volume §14](adr/SEC-git-config-in-a-volume.md)). The answer's `gitVolume`
is `{ "removed": "<volume>" }` then, `{ "kept": "<volume>", "error": "…" }` where the engine
refused, which stops nothing else of the removal, and null without such a volume. Its folder of
Claude Code's data stays too, but where `claudeData` is `remove`: then it goes with its record
and the volume `brood-claude-<name>` of a Workspace without Claude Code's login, once the
container is gone, following no symbolic link
([OPS-claude-data-kept-per-workspace §8, §10](adr/OPS-claude-data-kept-per-workspace.md)). Another
word than `keep` or `remove` is refused with `400` before anything goes. Where
Sessions run and `force` is not `true`, the server answers `409` and removes nothing. It does the
same, with no Session in `sessions`, where it cannot list them: the Workspace is paused, its Brood
Server does not answer within 10 seconds, or the engine fails while Brood asks. `error` then says
which.

```json
{ "error": "Sessions run in 'app'; force=true removes it with them", "sessions": [{ "id": 1, "kind": "terminal", "command": [] }] }
```

Otherwise it answers what it removed:

```json
{ "removed": "app", "container": "3f2a9c81d0e4…", "source": "/home/me/src/app",
  "claudeData": { "kept": "/home/me/.local/share/brood/claude/app" } }
```

`claudeData` is `{ "removed": "<folder>" }` where it went, and null for a container without a
folder. A folder without its record beside it is none of Brood's and stays, answered as kept; the
volume `brood-claude-<name>` that bears Brood's label goes all the same. A folder that could not
be removed answers `500`, its `error` naming the removed container, beside `removed`, `container`,
and `gitVolume` of what went
([ARC-start-removal-steps-shared §6](adr/ARC-start-removal-steps-shared.md)). `404` answers a
name no Workspace has, and `502` an engine that failed otherwise. The events stream reports the
Workspace gone. The web UI asks before it removes, with keeping the folder of Claude Code's data
checked, and again where Sessions run.

### `GET /api/v1/claude-data?size=<bool>`

Each folder of Claude Code's data in the data folder that `claude.dataFolder` names, sorted by
name ([OPS-claude-data-kept-per-workspace §11](adr/OPS-claude-data-kept-per-workspace.md)). `size`
is measured, without following a symbolic link, only where `size=true` asks for it; otherwise it
is null. It counts the volume `brood-claude-<name>` of a Workspace without Claude Code's login with
the folder, and `volume` names it, null where there is none. A volume whose folder is gone is
listed too, with the source its label names and a null `folder`; one without that label is none of
Brood's, and is neither listed nor removed.

```json
{ "dataFolder": "/home/me/.local/share/brood/claude",
  "folders": [
    { "name": "app", "folder": "/home/me/.local/share/brood/claude/app", "source": "/home/me/src/app", "workspace": "app", "size": 12998451, "volume": null },
    { "name": "old", "folder": "/home/me/.local/share/brood/claude/old", "source": "https://github.com/me/old.git", "workspace": null, "size": 3250012, "volume": "brood-claude-old" }
  ] }
```

`source` is what the folder's record names, null without one; `workspace` the Workspace whose
container's label names the folder, null where it is gone. `502` says the container engine could
not be reached.

### `DELETE /api/v1/claude-data/{name}`

Removes a folder whose Workspace is gone, with its record and its volume `brood-claude-<name>`,
and answers
`{ "removed": "<name>", "folder": "<folder>", "volume": "<volume>" }`; `folder` is null for a
volume whose folder was gone, and `volume` null where there was none. One whose Workspace exists
is refused with `409`; `DELETE /api/v1/workspaces/{name}?claudeData=remove` removes both. `404`
answers a name that is no folder's or volume's, `500` a folder that could not be removed, and `502`
a container engine that could not be reached.

### `POST /api/v1/workspaces/{name}/stop?force=<bool>`

Stops the Workspace's container with all it runs, and keeps the container with its files. A start
of the same source starts it again. One that does not run stays as it is. Where Sessions run and
`force` is not `true`, the server answers `409` with them, as the removal does, and stops nothing.
Otherwise it answers once the engine stopped it. `ran` is `false` for one that did not run:

```json
{ "stopped": "app", "container": "3f2a9c81d0e4…", "ran": true }
```

`404` answers a name no Workspace has, and `502` an engine that failed otherwise
([API-workspace-stop-keeps-container](adr/API-workspace-stop-keeps-container.md)).

### `POST /api/v1/workspaces/{name}/rebuild?force=<bool>`

Replaces the Workspace's container with a new one of its source and its Definition as they are now,
as `brood rebuild` does
([API-workspace-rebuilt-from-its-definition](adr/API-workspace-rebuilt-from-its-definition.md)). The
clone or the folder and the volumes stay. Where Sessions run and `force` is not `true`, the server
answers `409` with them, as the removal does, and changes nothing. The body is optional, and so is
each part of it:

```json
{ "noCache": false, "claude": true, "gh": true, "allowHostCommand": false, "allowHostPaths": [], "allowHostEnv": [], "allowExposure": false, "allowHostPorts": false, "logins": null, "display": false }
```

`noCache` pulls the base image again, and builds and installs everything anew. The others are those
of [`GET /api/v1/start`](#get-apiv1start). Where `logins` is left out or `null`, the new container
gets the logins of the old one, and the display it had stays too. What a Git URL was allowed on the
host is asked for again.

The answer is `200` with `application/x-ndjson`: the messages the server sends to a start, one a
line as each step begins. The last is `done` or `error`, so a refused Definition answers `200` too.
The old container goes right before `creating` ends, so each error before that leaves it as it was.
A client that goes away does not stop the rebuild. `400` answers a body that is no such request,
`404` a name no Workspace has, and `502` an engine that failed before the first step.

### `GET /api/v1/workspaces/{name}/sessions`

The Sessions of the running Workspace: its terminals and commands that run on without a client,
and those that ended and whose exit no client received yet. The answer, by id:

```json
[
  { "id": 1, "kind": "terminal", "command": [], "started": 1796580047, "attached": false, "watchers": 0, "exit": null },
  { "id": 2, "kind": "process", "command": ["sh", "-c", "make"], "started": 1796580101, "attached": true, "watchers": 2, "exit": { "code": 0, "signal": 0 } }
]
```

`command` is empty for the login shell; `started` counts seconds since the Unix epoch.
`attached` says whether a client writes, and `watchers` how many watch. It
refuses as the terminal does: `404`, `409`, or `502`.

### `POST /api/v1/workspaces/{name}/sessions/{id}/kill`

Sends a signal to the process group of a Session, without attaching to it. The body is optional:

```json
{ "signal": "KILL" }
```

`signal` is a name, with or without `SIG`, or a number, as Linux numbers it; `TERM` where none is
given. The answer is `{ "session": 3, "signal": 9 }`. A signal that cannot be read gets `400`; a
Session that has ended or is unknown, the error of the Brood Server. An interactive shell ignores
`TERM` and ends by `HUP`. The web UI's column of Sessions ends a Session by its button "End", a
login shell with `HUP` and any other with `TERM`, and offers `KILL` for one that runs on. It watches
one by its button "Watch".

### `GET /api/v1/workspaces/{name}/process?session=<id>&watch=<bool>`

A WebSocket attached to a process Session, such as one `brood exec` or Claude Code with a prompt
started. It takes the Session over from the client that writes to it. With `watch=true`, it
watches the Session as a terminal's watcher does: its input and signals are ignored. It refuses as
the terminal does.

| Direction | Message | Meaning |
|-----------|---------|---------|
| client → server | binary | Bytes for the command's standard input. |
| client → server | text `{"signal":2}` | A signal for the command's process group. |
| server → client | text `{"session":2}` | The id of the Session; the first message. |
| server → client | text `{"stdout":"…"}`, `{"stderr":"…"}` | What the command printed, the kept output first. |
| server → client | text `{"exit":{"code":0,"signal":0}}` | The command ended; the Session is gone, and the server closes. |
| server → client | text `{"taken_over":true}` | Another client attached; the server closes. |
| server → client | text `{"error":"…"}` | No such process Session, or the tunnel failed; the server closes. |

Closing the socket detaches; the command runs on.

### `GET /api/v1/containers`

The containers of the engine that Brood did not start, stopped ones included, as they change. A
container that carries the label `brood.workspace` or `brood.helper` is not among them
([API-foreign-containers-started-stopped-removed](adr/API-foreign-containers-started-stopped-removed.md)).
The server asks the engine once a second and sends the whole list when it changes. Every
5 seconds it counts what each running one uses, as `GET /api/v1/usage` counts a Workspace, and
sends the list again with the counts.

Server to client, text messages:

```json
{ "containers": [ {
  "id": "…", "name": "db", "image": "postgres:16", "state": "running", "status": "Up 2 hours",
  "created": 1765270000, "labels": { "com.docker.compose.project": "shop" },
  "ports": [ { "containerPort": 5432, "protocol": "tcp", "hostIp": "0.0.0.0", "hostPort": 15432 } ],
  "usage": { "cpuPercent": 1.5, "memory": 52428800, "memoryLimit": 8589934592, "pids": 7, "netRx": 0, "netTx": 0, "blockRead": 0, "blockWrite": 0 }
} ] }
```

```json
{ "error": "the container engine failed: …" }
```

`created` counts seconds since the Unix epoch. A port that is exposed and not published has
`hostIp` and `hostPort` null. The list is sorted by name, without regard to case, and the ports by
`containerPort`. `usage` is null for a stopped container and until its first count;
a count that failed is `{"error":"…"}`. The client sends nothing; the server ignores what it
sends. Closing the socket ends the stream.

### `GET /api/v1/containers/{id}/logs`

The logs of a container Brood did not start, by its id or its name: its last 200 lines, then each
it writes. A Workspace, a helper, or a container that is not there is answered with `404` before
the upgrade, and an engine that failed with `502`.

| Direction | Message | Meaning |
|-----------|---------|---------|
| server → client | text `{"stdout":"…"}`, `{"stderr":"…"}` | What the container wrote, its last lines first. |
| server → client | text `{"end":true}` | The container stopped; the server closes. |
| server → client | text `{"error":"…"}` | The engine failed; the server closes. |

The client sends nothing. Closing the socket ends the stream.

### `GET /api/v1/volumes`

The volumes of the engine as they change, each with the containers that mount it. Nothing in the
API creates, removes, or prunes one
([API-volumes-networks-watched-read-only](adr/API-volumes-networks-watched-read-only.md)). The
server asks the engine once a second and sends the whole list when it changes. Once a minute it
reads the size of each volume, as `docker system df -v` does, and sends the list again with the
sizes.

Server to client, text messages:

```json
{ "volumes": [ {
  "name": "shop_data", "driver": "local", "scope": "local",
  "mountpoint": "/var/lib/docker/volumes/shop_data/_data", "created": "2026-11-21T19:33:41+01:00",
  "labels": { "com.docker.compose.project": "shop" }, "brood": false, "size": 127127551,
  "containers": [ { "id": "…", "name": "db", "brood": false } ]
} ] }
```

```json
{ "error": "the container engine failed: …" }
```

`brood` is true for the volumes Brood creates, `dc-projects` and `brood-features`. `size` counts
bytes; it is null until the first reading, and where the engine gives none. `created` is the time
as the engine writes it. The list and the containers of each entry are sorted by name, without
regard to case. A container's `brood` is true for a Workspace and a helper. The client
sends nothing; the server ignores what it sends. Closing the socket ends the stream.

### `GET /api/v1/networks`

The networks of the engine as they change, each with the containers that join it. Nothing in the
API creates, removes, connects, or disconnects one. The server asks the engine once a second and
sends the whole list when it changes.

Server to client, text messages:

```json
{ "networks": [ {
  "id": "…", "name": "shop_default", "driver": "bridge", "scope": "local", "internal": false,
  "created": "2026-10-06T12:14:20+02:00", "labels": { "com.docker.compose.project": "shop" },
  "subnets": [ { "subnet": "10.89.2.0/24", "gateway": "10.89.2.1" } ],
  "containers": [ { "id": "…", "name": "db", "brood": false } ]
} ] }
```

```json
{ "error": "the container engine failed: …" }
```

A subnet without a gateway has `gateway` null. The list is sorted, and the
containers are named, as in `GET /api/v1/volumes`. The client sends nothing. Closing the socket
ends the stream.

## The web UI

`GET /` serves the web UI, and with it `/app.js`, `/style.css`, and the vendored files under
`/vendor/`. It is plain HTML and JavaScript without a build step. It lists the Workspaces, starts
new ones from a folder it lets the user choose or from a Git URL, and opens a terminal, Claude Code,
the files, and the Sessions of the one selected. Of a stopped one it shows the details alone. It
lists the other containers of the engine apart from them, those of a Compose project under its name,
and shows the details and the logs of the one selected, which it starts, stops, or removes after it
asked. Below them it lists the volumes and the
networks of the engine, grouped the same way, and shows the facts and the users of the one selected.
It measures the storage of the Workspace or the container whose details are open, again after a
rest, and at once on a click. At the foot of the list it shows the used and the free space of the
engine's disks, and how many CPUs the engine offers. *About*, in the menu there, says what Brood is
and names the version of `brood serve`. It uses the endpoints and streams above, and
nothing else.

## What a release's notes name

The notes of a release of Brood
([Releases of Brood](../CONTRIBUTING.md#releases-of-brood)) name, for the range since the last
release, each change in this list that the range holds. Each names its criterion or ADR, as the
hand-off of its merge does:

- **The API's answers.** Every field of an answer that is new, gone, or changed in meaning, by its
  endpoint, such as a new field `folder` of `GET /api/v1/start/preview`.
- **The API's status codes.** Every status an endpoint answers anew or no more, such as a `504`
  where a read of the host does not answer.
- **The streams.** Every message of a stream that is new, gone, or changed, such as a phase of
  `GET /api/v1/start`.
- **The Brood Server's protocol.** Whether `PROTOCOL_VERSION` moved. Where it moved, the notes say
  that `brood restart-server` is needed; where it stayed, that it is not.
- **The CLI.** Every command, option, and output a script reads that is new, gone, or changed.
- **The bounds.** Every bound, such as a time or a count, as the ADR that decides it states it, and
  each place it does not hold yet.
- **What a user does.** The steps to take the release up, one list for a user and one for a client
  of the API.

A change a user cannot see or follow, such as one inside a module, is left out.
