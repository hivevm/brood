# Architecture — Brood

> The system **as it stands today**: the parts it is built from, what each is responsible for, and
> how they fit together. It holds no rule and no decision. It names the ADR behind each structural
> choice; where it disagrees with an accepted ADR, the ADR is right and this document is stale. It
> is updated in the same change as the structure it describes
> ([NUC-documents-are-fixed](adr/NUC-documents-are-fixed.md)).
>
> **Last design revision:** 2026-12-28, due after 150 changes. The number is this project's to set
> ([NUC-design-is-revised §4](adr/NUC-design-is-revised.md)).

## Context

What sits outside the system and what crosses its boundary. A diagram earns its place here more
than anywhere else, and none beats one that has stopped being true.

```
 host                                    │ Workspace (a Dev Container)
                                         │
 brood ──► brood-core ──Docker API──► engine ──exec -d──► brood-server serve  (runs on)
   │            │  (bollard, upload)     │                    ▲ /run/brood/<uid>/server.sock
   │                                     └──────exec──► brood-server relay
   │                                                          ▲ stdin / stdout
   └─► brood-client ◄══ gRPC over HTTP/2 on the Exec Tunnel ══╝
                                         │   no host socket, no daemon in reach; a port only for Listen
```

`brood` runs on the host and alone holds the engine's API. The Brood Server runs in the Workspace
as long as the container does. Each Exec Tunnel reaches it through a relay on a Unix socket that
only its user enters
([API-server-relay-and-listen-ports](adr/API-server-relay-and-listen-ports.md)).
The trust boundary between host and Workspace is the specification's *Threats*.

More crossings sit beside the diagram. `brood serve` offers the local API on the host's
loopback, where a browser or another UI drives Brood
([API-ui-through-local-http-api](adr/API-ui-through-local-http-api.md)). A `brood daemon` on the
host serves each forwarded port of a Workspace on the host's loopback, and answers its clients on
a Unix socket of the host's user
([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)). The engine pulls
images from their registries, and short-lived helper containers fetch Features from a registry
and clone Git URLs from their remotes. The host's `curl` loads Claude Code from Anthropic for the
Workspaces that lack it; where it cannot, Anthropic's installer downloads it in the Workspace
([OPS-programs-current-from-host-copies](adr/OPS-programs-current-from-host-copies.md)).
It loads `gh` from the releases of `github.com/cli/cli` alike.
Where a collector is named, `brood serve` sends its own and its Workspaces' telemetry to it over
OTLP, and each Workspace's software reaches the same collector through a port `brood daemon` holds
([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)).

## Building blocks

The parts the system is made of, each with one responsibility, named in the vocabulary of
[`GLOSSARY.md`](GLOSSARY.md). One level deep, deeper only where the size of a part earns it. The
golden path and the test pattern an agent copies from are named here.

The seven crates and the edges allowed between them are
[ARC-crates-with-local-api](adr/ARC-crates-with-local-api.md).

- **brood-proto** — the gRPC service `brood.v1.Brood` and `PROTOCOL_VERSION`, compiled by protox
  without a transport
  ([OPS-rust-workspace-checks-declared](adr/OPS-rust-workspace-checks-declared.md)). It holds no
  logic.
- **brood-server** — the Brood Server: a library whose `serve` runs the service on one HTTP/2
  connection over any byte stream, and a binary of five modes. `serve` listens on the user's
  socket and serves each connection, `relay` joins its standard streams to that socket, `stop`
  ends the running server, `prune` removes the folders of old servers, and no argument serves the
  standard streams. Its module `daemon` makes and checks the socket's directory, holds the lock
  that keeps one server per user, and finds the folders `prune` removes. Its
  module `sessions` holds the Sessions every connection shares: each terminal and each command
  started as one, with its kept output, the client attached, and its exit until a client
  confirms it ([API-sessions-resume-where-stopped](adr/API-sessions-resume-where-stopped.md)). Its
  terminal runs the user's login shell on a pseudo-terminal, served by plain threads, and its
  module `forward` connects a forwarded port's call to a server inside the container. It also
  listens for the call `Listen` and joins each connection it accepts to a call `Accept`
  ([SEC-host-ports-allowed-per-start](adr/SEC-host-ports-allowed-per-start.md)). Its
  module
  `ports` reads the ports that listen from `/proc/net` once a second, and streams their changes
  by the call `WatchPorts`. Built static for musl
  ([OPS-release-is-one-static-archive](adr/OPS-release-is-one-static-archive.md)). It knows
  no engine.
- **brood-devcontainer** — the Definition: finds a source folder's `devcontainer.json`, strips its
  comments, substitutes its variables, and resolves the subset Brood interprets into a model. It
  refuses every other property by name
  ([API-definition-subset-grown-by-adrs](adr/API-definition-subset-grown-by-adrs.md)).
  Its module `build` reads the Dockerfile's build
  ([ARC-images-built-from-dockerfile](adr/ARC-images-built-from-dockerfile.md)), and `run_args`
  the run arguments of the named list
  ([API-run-args-named-or-refused](adr/API-run-args-named-or-refused.md)) and, with
  `host_requirements`, the requirements on the host. Its module `ports` reads `forwardPorts` and
  the ports' attributes, `brood` reads `appPort` and `customizations.brood`, `lifecycle` the
  lifecycle commands, and `vscode` a Workspace's `.vscode`. It knows no engine and no async
  runtime.
- **brood-core** — the `Backend` trait and the Docker Backend, its module `docker`
  ([ARC-backends-open-to-new-operations](adr/ARC-backends-open-to-new-operations.md)), and in its
  module `place` `open_tunnel`, which places the Brood Server, starts it where none runs, and opens
  a tunnel through its relay, and `restart_server`, which ends it
  ([SEC-servers-placed-and-pruned](adr/SEC-servers-placed-and-pruned.md)). It takes the binary
  from `BROOD_SERVER_DIR`, from the binaries its build script embedded where
  `BROOD_EMBED_SERVER_DIR` named them, as the release build does, or from the folder
  `brood-server/` beside `brood`
  ([OPS-release-is-one-static-archive](adr/OPS-release-is-one-static-archive.md)). Its module
  `workspace` names Workspaces, starts each from its Definition, finds them by their labels, and
  removes them
  ([ARC-record-labels-in-one-module](adr/ARC-record-labels-in-one-module.md)).
  Its module `phases` holds the phases a start reports, where it reports them, and what it
  reached, which `workspace`, `start_steps`, `build`, `features`, `display`, and `rebuild` take
  from it alone.
  Its module `start_steps` settles what a UI asked of a start or a rebuild with the settings,
  and calls `workspace::start` or `rebuild::rebuild`.
  Its module `removal` removes a Workspace with its container, git's volume, and its folder of
  Claude Code's data with that folder's volume, and a kept folder whose Workspace is gone; its
  module `ending` guards a stop, a rebuild, and a removal while Sessions run. Both UIs call these,
  and no UI chains their parts
  ([ARC-start-removal-steps-shared](adr/ARC-start-removal-steps-shared.md)).
  Its module `rebuild` replaces a Workspace's container with one of its source and Definition as
  they are now, and its module `aside` keeps the old images while a rebuild without the cache
  builds them anew
  ([API-workspace-rebuilt-from-its-definition](adr/API-workspace-rebuilt-from-its-definition.md)).
  Its module `labels` holds the key of every label Brood writes, on containers, volumes, and
  derived images. It writes a new container's record and reads the choices a container keeps as
  `Kept`, which the list, a start, a rebuild, and `brood-api` read alone
  ([ARC-record-labels-in-one-module](adr/ARC-record-labels-in-one-module.md)).
  Its module `build` builds a Definition's Dockerfile
  ([ARC-images-built-from-dockerfile](adr/ARC-images-built-from-dockerfile.md)), and by its module
  `build::ignore` leaves out what its `.dockerignore` names. Its module `features` fetches
  Features by a helper container and commits them into a derived image
  ([ARC-features-fetched-and-committed](adr/ARC-features-fetched-and-committed.md)), and its module
  `ids` gives the remote user of a host folder the host user's IDs
  ([ARC-host-ids-for-remote-user](adr/ARC-host-ids-for-remote-user.md)). Its module
  `host_access` names each path and variable of the host a Git URL's Definition reaches, which a
  start allows only by name
  ([SEC-host-access-asked-each-start](adr/SEC-host-access-asked-each-start.md)). Its module `home`
  keeps the host user's home from every Workspace but through its folder and its logins
  ([SEC-home-via-workspace-and-logins](adr/SEC-home-via-workspace-and-logins.md)). Its module
  `logins` holds the choice of the host's login or none per program, and keeps no profiles; its
  module `claude` mounts the logins so chosen or withholds them, its module `claude_data` lays a
  folder of each Workspace's own over the places of each use in Claude Code's folder, and the
  user's settings read-only over the rest, and lists, measures, and removes those folders, a
  Workspace's after its container and only where asked
  ([OPS-claude-data-kept-per-workspace](adr/OPS-claude-data-kept-per-workspace.md)), its module
  `git_config` writes the
  host's git configuration and the git profile a start chose into the Workspace's volume
  `brood-git-<name>` through the engine, by an archive upload into a container of the clone
  helper's image that is never started, and mounts it read-only at git's system level, with `gh`
  as git's helper for GitHub where `gh`'s login is given; for a container from before the volume
  it writes the copy under `brood/git` that it binds
  ([SEC-git-config-in-a-volume](adr/SEC-git-config-in-a-volume.md)),
  its module `own_volume` names, labels, creates, and removes both volumes of a Workspace's own,
  git's and Claude Code's data's, by their kind, and refuses one without the label `brood.source`,
  its module `host_copy` keeps the host's copies of Claude Code and `gh`, its module `gh` places the
  second in a Workspace
  ([OPS-programs-current-from-host-copies](adr/OPS-programs-current-from-host-copies.md)),
  and its module `socket` keeps the engine's socket out of every Workspace
  ([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md),
  [SEC-engine-socket-kept-out](adr/SEC-engine-socket-kept-out.md)). Its module `settings` reads and
  writes the user's settings, which give a start its defaults
  ([API-settings-file-with-program-keys](adr/API-settings-file-with-program-keys.md)). Its module
  `xdg` finds the host's folders from `HOME` and the XDG variables for every other module, those
  of `brood-api` and `brood-cli` included, and counts a relative or empty variable as unset, and
  its module `paths` alone resolves a host path,
  by the kernel's reading and by the text's: a source an engine binds is judged by both, and a path
  Brood opens or names itself reads as the kernel resolves it
  ([SEC-home-via-workspace-and-logins](adr/SEC-home-via-workspace-and-logins.md)). Its module
  `mount_rules` alone calls the rules of a mount from the host, in one order for each source of a
  start: the engine's socket, the home, the seed of Claude Code's plugins, the logins and git's
  configuration, and a Git URL's host access, then the clones of other repositories it may
  reach. It runs them within the start's `Budget`, and judges the Features' mounts once they are
  fetched. Its module
  `trust` matches a Git URL against the trusted sources among them, and its module `clones` records
  each clone Brood makes, so that no other passes for one
  ([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)). Its module
  `clones` alone tells whether a container's source is a Git URL's, for a start by folder and a
  rebuild alike
  ([SEC-host-access-asked-each-start](adr/SEC-host-access-asked-each-start.md)). Its module
  `git` clones a Git URL by a helper container
  ([ARC-git-urls-cloned-by-helper](adr/ARC-git-urls-cloned-by-helper.md)). Its module `bounded`
  reads a folder of the host in a thread of its own and gives it up after 10 seconds
  ([API-host-folder-reads-bounded](adr/API-host-folder-reads-bounded.md)). The API's listing of
  the host's folders, a start's folder, and the start preview follow that bound. A start, a
  rebuild, and a clone into a host folder read their folder within one `Budget` of that bound,
  from its first read on; the engine's calls between the reads do not count against it. At most
  16 of its reads run at once in the process, those of the API's listing, the start preview, and
  the disks included. A read counts from its thread's start until it answers, also once given
  up, and one more is refused at once. Its module `display`
  reads the host's Wayland socket, X11 display, and GPU for a container that asks for them, gives
  them to it, and writes and removes its X11 cookie
  ([SEC-host-display-only-where-asked](adr/SEC-host-display-only-where-asked.md)), and its module
  `opener` opens a URL in the host's browser
  ([API-host-browser-opened-on-request](adr/API-host-browser-opened-on-request.md)). It speaks no
  gRPC.
- **brood-client** — `Connection`: the HTTP/2 client over an Exec Tunnel, the Handshake, and one
  method per call. A streaming call returns a handle, such as the `Terminal` of
  `Connection::terminal` or the `Process` of `Connection::run_session`; `attach` and
  `attach_process` return them for a Session that runs, and `sessions` lists them. Its module
  `forward` holds a Workspace's host ports: those its Definition names, and those `WatchPorts`
  finds, each at the same host port or the next free one. It carries each TCP connection as a
  call `Connect` and each UDP port's datagrams as a call `Datagrams`, and closes them all when the
  tunnel's ping fails. Its `reach_host` holds a port of the host's loopback the Workspace reaches,
  through the calls `Listen` and `Accept`. `brood daemon` holds forwards through this module, and
  the ports of the labels `brood.host-ports` and `brood.collector-port` through `reach_host`
  ([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)).
  `brood forward --host-port` holds the ports it names through `reach_host`. `reach_host` refuses a
  host port where a container engine answers `GET /_ping`, and otherwise knows no engine. Its
  module `claude` asks the login shell for Claude Code, and installs it from the host's copy or by
  Anthropic's installer
  ([OPS-programs-current-from-host-copies](adr/OPS-programs-current-from-host-copies.md)).
- **brood-api** — the local HTTP and WebSocket API of `brood serve`, on axum, with the web UI
  embedded under `web/`. It checks the token and the origin of every request first, and reaches
  Workspaces through `brood-core` and `brood-client` as the CLI does. Every UI uses this API alone
  ([API-ui-through-local-http-api](adr/API-ui-through-local-http-api.md)); its endpoints are in
  [`API.md`](API.md). Its module `after_start` takes the steps after a start, for the API's start
  and for `brood up` alike: it places the server, installs `gh` and Claude Code where the
  Workspace lacks them, brings an older Claude Code up to the host's copy
  ([OPS-programs-current-from-host-copies](adr/OPS-programs-current-from-host-copies.md)), and runs
  the lifecycle commands through a `Connection`
  ([ARC-start-removal-steps-shared §7](adr/ARC-start-removal-steps-shared.md)); its module
  `lifecycle` runs those commands
  ([SEC-lifecycle-and-host-commands](adr/SEC-lifecycle-and-host-commands.md)). Its module
  `settings` reads and changes the user's settings for the page, the trusted sources among them
  ([API-settings-file-with-program-keys](adr/API-settings-file-with-program-keys.md)), and its
  module
  `logins` answers which logins a start without a choice gives, and why: the trusted source, or a
  local folder's GitHub remote, which presets the start form's switch of `gh`'s login. It never
  answers a login ([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)). Its
  module `start_preview` answers whether a source is a Git URL, the folder it clones into, and the
  Workspace's name and folder, by `start_steps::named` of `brood-core`, which the start names them
  by too, a relative folder, which a start refuses, by its text alone and without a read, so that
  the start form of the page works out none of them; without an answer, the page
  takes the source from the start's `done`
  ([API-ui-through-local-http-api](adr/API-ui-through-local-http-api.md)). Its module
  `conversations` lists a Workspace's conversations with Claude Code and passes their transcripts
  on unread
  ([API-conversations-listed-by-transcript](adr/API-conversations-listed-by-transcript.md)). Its
  module `usage` reads
  what a Workspace uses, for `brood stats` and the API alike: the engine's count through the
  Backend, and its peaks and the Brood Server's own share through a `Connection`, from the
  container's cgroup and `/proc` ([API-workspace-usage](adr/API-workspace-usage.md)). Its module
  `telemetry` sends `brood serve`'s and its Workspaces' metrics, logs, and traces to a collector
  over OTLP, by HTTP or gRPC
  ([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)).
  It reads the counts, the settings, and the Workspaces' logs and Sessions for it in tasks of its
  own, which `serve` starts through `follow` and which end with `serve`. It
  keeps whether each signal arrived there
  ([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)). Its
  `Holder` holds the forwards of every running Workspace for `brood daemon`, and its `found_rule`
  decides which found port a holder serves. It opens the host's browser where a port's attributes
  ask, and holds the host's ports a Workspace reaches
  ([SEC-host-ports-allowed-per-start](adr/SEC-host-ports-allowed-per-start.md)). Its module
  `containers` streams the foreign containers with their counts, and the logs of one, and starts,
  stops, or removes one, through the Backend alone
  ([API-foreign-containers-started-stopped-removed](adr/API-foreign-containers-started-stopped-removed.md)).
  Its module `volumes_networks` streams the volumes and networks of the engine with the containers
  that use each, and the size of each volume, and changes none of them
  ([API-volumes-networks-watched-read-only](adr/API-volumes-networks-watched-read-only.md)). Its
  module `storage` measures what one container holds on the disk, only when a client asks
  ([API-container-storage-measured-on-demand](adr/API-container-storage-measured-on-demand.md)). Its
  module `engine` answers how many CPUs the engine offers its containers
  ([API-engine-capacity-shown](adr/API-engine-capacity-shown.md)). Its module `disks` reads the used
  and the free space of the file systems that hold the engine's data
  ([API-engine-capacity-shown](adr/API-engine-capacity-shown.md)). Its module `host_display` tells
  whether the host has a display to give. Its module `host_folders` lists the names of the folders
  in one folder of the host, for the start of a Workspace
  ([API-host-folders-listed-by-name](adr/API-host-folders-listed-by-name.md)). Its module `run` runs
  the tasks and launch configurations of a Workspace's `.vscode`, which the module `vscode` of
  `brood-devcontainer` reads, for `brood task`, `brood launch`, and the API alike. Its `dispatch`
  alone expands a compound and starts what runs detached; each part's address opens on its own,
  `brood launch` waits for them, and the API answers once the parts started. A caller runs only the
  main command it asked to attach
  ([API-vscode-runs-with-guessed-uri](adr/API-vscode-runs-with-guessed-uri.md)). Its module `lines`
  cuts a process's standard output and standard error into lines, with a buffer per stream, for
  `run`, for the log records of `telemetry`, and for the terminal's side of `brood launch`. The page
  under `web/` is plain scripts without a build step: `app.js` the page, `claude.js` the chat on one
  open Claude Code
  ([API-chat-holds-one-restartable-claude](adr/API-chat-holds-one-restartable-claude.md)),
  `conversations.js`, `tools.js`, and `markdown.js` what the chat shows, `markdown.js` building
  nodes and parsing no HTML, `settings.js` the settings dialog, and `vendor/` xterm and facet's
  browser bundle, whose components the page takes up where facet has one and whose typeface and
  colour roles the page's surfaces, text, lines, and accent follow
  ([ARC-web-ui-controls-from-facet](adr/ARC-web-ui-controls-from-facet.md)); `build.rs` embeds the
  scripts, style sheets, and typeface files that the bundle's `SHA256SUMS` lists. `app.js` also
  holds the dialog *About*, which shows the version that `GET /api/v1/version` reports of this
  `brood serve`. The chat's menus offer the models and effort levels that the Workspace's Claude
  Code names in its answer to `initialize`, and a fixed list until it has answered. A chat whose
  conversation Claude Code no longer has begins anew.
- **brood-cli** — the `brood` binary, which joins core, client, and API. Its module `session`
  drives a Session from brood's own streams: a command's from standard input, output, and error,
  a terminal's from the local terminal. It maps how brood left a Session to its exit status, and
  its loops take their streams, signals, and the connector that opens a broken tunnel again as
  parameters, so that its tests run over an in-process server. Its module `daemon` runs
  `brood daemon` and is its client: the socket's directory, the lock, the start on demand, and
  `status` and `stop`. Its module `run` is the terminal's side of `brood task` and `brood launch`:
  it lists the tasks and launch configurations, asks for their inputs on the terminal, and writes
  what runs, opening the host's browser where a configuration's `serverReadyAction` asks; the
  API's module `run` dispatches them
  ([API-vscode-runs-with-guessed-uri](adr/API-vscode-runs-with-guessed-uri.md)). Its tests hold the
  structural test of the crate graph and most integration tests against a real engine.
- **The golden path** — a call end to end: `Ping` from its definition in `brood-proto`, through
  `BroodService` in `brood-server`, to `Connection::ping` in `brood-client`, and `brood ping` in
  `brood-cli`. A new call takes the same four steps.
- **The test pattern** — `crates/brood-client/tests/handshake.rs`: the client and the server's
  service in one process, joined by `tokio::io::duplex` in place of the Exec Tunnel. Where a test
  needs several tunnels to one server, as for Sessions, it shares one service through
  `serve_shared`, as `crates/brood-client/tests/sessions.rs` does. What crosses a real engine is an
  `#[ignore]` test, such as `exec_tunnel.rs` or `workspaces.rs` under `crates/brood-cli/tests/`, or
  `engine.rs` under `crates/brood-api/tests/`. Such a test names what it makes by `unique::name` of
  `crates/brood-cli/tests/unique/mod.rs`, which the tests of `brood-api` include by its path, and
  `unique_names.rs` refuses one named by the process id alone. It runs through
  `scripts/check-integration.sh` wherever `docker info` answers; the Dev Container has no engine and
  skips it. The jobs `integration`, `podman`, and `kiri` of CI require it, each on its own engine,
  and the weekly workflow `idle-tunnel` runs it with `--idle`. The core is tested through a fake
  `Backend`, its test module `fake`. The page tests of `crates/brood-api/tests/page/mod.rs`, a
  module of the API tests, drive the page in a headless Chromium over the DevTools protocol; they
  skip where no browser is found, and fail so in CI. The API tests wait through `wait` of
  `crates/brood-api/tests/wait/`, for the state they read next, and its `check` refuses a sleep of
  theirs outside it that names nothing it outlasts. A test that decides a rule by reading Brood's
  sources as text reads them through `crates/brood-core/src/source_files.rs`, a test module of
  `brood-core` that the tests of `brood-cli` and `brood-api` include by its path.
  `crates/brood-cli/tests/handbook.rs` holds the handbook's tables to the commands and properties
  `brood` has. A test meets a host folder that does not answer through `bounded::hold` of
  `brood-core`, which holds every bounded read below that folder under a short bound, counted apart
  from the process's reads.

## How it runs

The few paths worth following end to end, such as a request, a job, or a build, and where state
lives between them. Only what a newcomer would otherwise reconstruct from code.

`brood ping <container>`:

1. `brood-core` inspects the container: its id, its environment, its image's architecture, and
   the `remoteUser` of its `devcontainer.metadata` label. It reads that label's `remoteEnv` only on
   a container that carries `brood.workspace`, since another tool may leave variables in it that
   Brood does not resolve.
2. It takes a lock of the host's user for the container, `brood-<uid>/place-<container>.lock` in
   the temporary directory, so that the CLI and the UI place and start one after the other. After
   ten seconds it goes on without it. It reads the Brood Server for that architecture from the
   server directory. Its path in the container names the version and the first 16 hexadecimal
   digits of its SHA-256: `/opt/brood/<version>-<digest>/brood-server`. A stat of that path that
   reports the binary's size says it is in place; only an engine without the stat makes it
   download the binary to compare. Otherwise it packs the binary into a tar at that path, with
   `opt/brood/`, its folder, and `run/brood/` with the mode `1777`, and uploads it into the
   container's root.
3. It starts `brood-server relay` by an exec with attached streams, as the remote user. The relay
   connects to `/run/brood/<uid>/server.sock` and writes one byte first: `1` where a server
   answered, `0` where none did. Then it carries bytes only. Its standard output and input form
   the Exec Tunnel; standard error goes to `brood`'s standard error.
4. Where none answered, it starts `brood-server serve` by a detached exec, as the remote user and
   with the remote environment, and opens a tunnel through `brood-server relay --wait`, which waits
   up to five seconds for the socket. Each `${containerEnv:...}` in the remote environment takes its
   value from the container's environment, as the inspect of step 1 names it. A variable the remote
   environment unsets goes by name in `BROOD_UNSET`, and the server removes it from its own
   environment before it starts anything. The server makes `/run/brood/<uid>/` with the mode `0700`,
   or refuses one that is a link or has another owner or mode. It takes the lock `server.lock`
   there, or returns at once where another server holds it. It writes its process id to `server.pid`
   and listens on `server.sock`.
   Once a tunnel answers after an upload or a start, `brood-core` runs `brood-server prune` as
   root. It removes each folder under `/opt/brood/` of the form `<version>-<digest>` that no
   process runs from, as `/proc/<pid>/cmdline` and `exe` name them, its own excepted, and keeps
   one whose binary arrived in the last ten minutes, by its change time. A prune that fails, as
   where a rootless engine keeps the image's root out of reach, is named on standard error and
   fails nothing.
5. `brood-client` opens HTTP/2 on the tunnel and calls `Hello`. On another protocol version it
   drops the connection and reports both versions, the server's Sessions, and
   `brood restart-server`; otherwise `brood` prints what `Hello` reported, the server's process id
   among it.
6. When the client drops the connection, the relay's connection closes and the relay exits. The
   Brood Server runs on until the container stops.

`brood restart-server [<name>]` names the running server and its Sessions, places the binary as
above, and runs `brood-server stop` as the remote user:

1. `stop` names the children of the process `server.pid` names, where its command line shows a
   `brood-server serve`.
2. It connects to the socket and sends one byte, `0`, where a relay's connection starts with the
   HTTP/2 preface. This needs no signal between two execs, which an engine such as Kiri refuses.
3. On that byte, or on `SIGTERM`, the server sends `SIGHUP` to each Session's process group, and
   `SIGKILL` to those still running after two seconds. Then it removes its socket and ends.
4. Once the lock is free, `stop` hangs up the process groups of the children it named, which
   catches the commands bound to a call.
5. Where the lock is still held after five seconds, as with a server of an older release that
   knows only signals, `stop` sends `SIGTERM`, and `SIGKILL` five seconds later.

A server that does not answer is restarted all the same. The next tunnel starts the server of this
`brood`.

`brood shell <container>` opens the tunnel as above, then calls `Terminal`, a stream each way.
The terminal is a Session, which the module `sessions` of `brood-server` holds in a table that
every connection shares
([API-sessions-resume-where-stopped](adr/API-sessions-resume-where-stopped.md)):

1. The client sends `open` with its `$TERM`, its size, and the Workspace's folder, the container's
   working folder. The server opens a pseudo-terminal of that size and starts the login shell of
   its user from `/etc/passwd`, or `/bin/sh`, in that folder. Where its user cannot enter the
   folder, the shell starts in the home. The shell leads
   a new session whose controlling terminal it is. The server opens the terminal with
   `O_NOCTTY`, since under runc the server leads a session of its own.
   It holds the shell as a Session with the next id, and answers with that id first.
2. A thread reads the terminal's output, keeps its last 1 MiB, and forwards it to the client
   attached; another writes what that client sends. A resize sets the pseudo-terminal's size,
   and the kernel signals the shell.
3. `brood` puts the local terminal in raw mode where it is one, and sends a resize on `SIGWINCH`.
   It reads the detach keys as a detach, Ctrl-P Ctrl-Q unless `--detach-keys` or
   `BROOD_DETACH_KEYS` names others, and detaches on `SIGTERM` and `SIGHUP` too.
4. When the shell ends, the server waits up to 250 ms for its last output and sends its exit
   status last; `brood` exits with it. A background job that still holds the terminal does not
   delay it. Where no client is attached, the Session keeps the status until the next attach
   receives it, and is gone then.
5. When the client drops the call, or the connection ends, the client is detached. The server
   sends the shell no signal. `brood` opens a broken tunnel again, with a pause that doubles from
   250 ms up to 4 s, for up to 30 seconds, and attaches as before, to write or to watch. The
   server tells each client `from`, where in all the Session's output the bytes it sends start,
   and again wherever the kept output dropped bytes before they went out. The client counts on
   from there; its `attach` names that count in `after`, and the server leaves the kept output
   before it out, so that nothing comes twice. Each connection names an identity of its client
   when it writes: `brood` one per run, the API one per view. The list of the Sessions names the
   writer's. A reattach whose identity writes takes its own old attach back at once. One that
   finds another identity writing waits, and leaves after 30 seconds as taken over; it takes
   nothing back. Its attach says `reclaim`, so the server refuses it where another identity came
   to write since the list. A Session the server no longer holds ends the tries. What is typed
   meanwhile waits for the new tunnel; a signal or the detach keys end the tries. A watcher that
   fell behind ends with its own status, and attaches no more.
6. `brood attach <id>` sends `attach` with the id and its size in place of `open`. The server
   sends the id, the kept output, and then the output as it comes. It sets the size and sends
   `SIGWINCH` to the terminal's foreground process group, so that a full-screen program redraws.
   A client that was attached is sent `taken_over` and detached first. `brood attach --watch`
   sends `attach` with `watch`: the Session lists it among its watchers, sends it what it sends
   the writer, and takes nothing over. It sets no size. Output goes to a watcher by a bounded
   queue; a watcher whose queue is full is dropped, so that it never holds back the writer.
   `brood sessions` calls `ListSessions`, which counts the watchers, and `brood kill <id>` calls
   `KillSession`, which signals the Session's process group without an attach. Output that comes
   while the kept output still goes out waits behind it: the attach is live only once no older
   output is left.
7. A `detach` from the client, such as Ctrl-P Ctrl-Q, goes behind every key typed before it.
   The server answers `detached` once they went in, and the client ends the call then.
8. A client confirms an exit it received with `exit_received`; only then is the Session gone. An
   exit whose client vanished first waits for the next attach.
9. An `open` with a command makes the login shell run it in place of an interactive session,
   by `-c 'exec "$0" "$@"'`, in the working directory the client names. `brood claude` opens
   Claude Code so, in the Workspace's folder, which the engine reports as the container's
   working directory.

The files and processes services ride the same tunnel (G-4):

1. A path is absolute and holds no `..`. The server refuses any other path before it touches the
   file system. Reads, writes, and listings run on tokio's blocking threads; a file crosses in
   chunks of 64 KiB.
2. `Run` starts a command in a process group of its own, with its three standard streams piped.
   Plain threads forward its output and write its input, as for the terminal.
3. Once the command ended, the server forwards the rest of its output while it keeps coming, up
   to 250 ms of silence, and sends its exit status last. A signal from the client goes to the
   command's process group.
4. A `start` with `session` makes the command a Session, as a terminal is: its standard output
   and error are kept apart, and an `attach` with its id brings them back. Without it, the
   command is bound to its call, and a dropped call sends its group `SIGHUP`; Brood's own steps
   after a start run so. `brood exec` starts a Session, joins it to `brood`'s own standard
   streams, and ends with its status. Ctrl-C sends `SIGINT`; `SIGTERM`, `SIGHUP`, `SIGQUIT`, and a
   lost tunnel detach. The UI's chat holds one Claude Code open as such a Session and writes each
   prompt to its input
   ([API-chat-holds-one-restartable-claude](adr/API-chat-holds-one-restartable-claude.md)).
5. A `start` with `login_shell` runs the command through the login shell, as the terminal does.
   `brood claude -p` runs Claude Code so, and closes its input at once where `brood`'s own is a
   terminal, since Claude Code reads a piped input up to its end.
6. Each Session finds its id in `BROOD_SESSION`. The module `conversations` of `brood-api` reads it
   from the process of each conversation that `claude agents --json` names, and so tells which
   Session runs it
   ([API-conversations-listed-by-transcript](adr/API-conversations-listed-by-transcript.md)).
   It reads a transcript in parts with `tail` and `head` in the container, and parses no line.

`brood up <folder>`:

1. The CLI parses its options, and the API its JSON, into `start_steps::Options`. The module
   `start_steps` of `brood-core` settles them once for both UIs: the shared logins are the host's
   and are refused beside another choice, the collector and the pin of a host command come from
   the caller, and the settings fill in the rest. It then calls `workspace::start`, or
   `rebuild::rebuild` for a rebuild; each UI calls `after_start` next
   ([ARC-start-removal-steps-shared](adr/ARC-start-removal-steps-shared.md)).
   `workspace::start` takes the call's `workspace::Request`, which holds what the caller asked
   alone, beside the `settings::Filled` that the module `settings` makes of the settings: the
   default logins, the trusted sources, the default choice of git and the git profiles, the folder
   to clone into, the folder of Claude Code's data, and the telemetry with its collector's port.
   Before it
   calls the engine, `brood-core` checks the folder's name, and `brood-devcontainer` reads
   its Definition. A property outside the subset ends it here. The call, else the settings
   `logins.claude` and `logins.gh` for a local folder, chooses the logins. With `logins.gh` `auto`,
   `git::github_remote` reads the `config` of the repository that holds the folder, as text, for a
   GitHub remote, and the
   phase `logins-by-remote` names what it found. A Git URL gets none unasked, but for a trusted
   source's. The choice names the host's login or none for each program. The call's `--git`, else
   `git.default`, chooses the git configuration. The steps that check the Definition then run in
   this order, for each source. The module `socket` takes a mount of the engine's socket out of
   the Definition, and a mount of a folder that holds the socket ends it
   ([SEC-engine-socket-kept-out](adr/SEC-engine-socket-kept-out.md)). The module `home` then ends
   it where the Workspace folder is the home, holds it, or meets one of Brood's folders or a
   login's, and where a mount from the host lies in the home, holds it, or meets one of those
   folders, but for one in the Workspace folder, whatever the logins and the start allow
   ([SEC-home-via-workspace-and-logins](adr/SEC-home-via-workspace-and-logins.md)). The module
   `claude_data` ends it where a mount lies at, in, or around `/brood/claude-plugins`, or where the
   Definition sets `CLAUDE_CODE_PLUGIN_SEED_DIR`. Where a login is withheld, a `${localEnv:...}`
   of its variable ends it; a mount that reaches it the module `home` ended already. Where a login
   is given, the module `claude` adds a bind of the host's folder, and for `gh` of its `hosts.yml`
   alone. It leaves out the Definition's own mounts of a login's folder or at its place, and names
   them ([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)). The module
   `git_config` ends it where the Definition sets git's variables or mounts at, in, or around
   `/brood/git`, and gives `GIT_CONFIG_SYSTEM` of the choice, and `gh` as git's helper where the
   login of `gh` is given; a new container mounts the volume `brood-git-<name>`, read-only
   ([SEC-git-config-in-a-volume](adr/SEC-git-config-in-a-volume.md)). For a new
   container of a Git URL, the module `host_access` then names each path of the host left in its
   mounts, and each variable of the host it reads, that the start does not allow by name. One
   such ends it
   ([SEC-host-access-asked-each-start](adr/SEC-host-access-asked-each-start.md)). The ports of
   `customizations.brood.hostPorts` hold for a local folder, and for a Git URL only with
   `--allow-host-ports` or `allowHostPorts`; without it, `decide_step` refuses a new container of a
   Git URL that names them, and the refusal `CoreError::HostPorts` carries the ports
   ([SEC-host-ports-allowed-per-start](adr/SEC-host-ports-allowed-per-start.md)). An `appPort` that
   names a host address is exposed there for a local folder, and for a Git URL only with
   `--allow-exposure`; without it, a new container of a Git URL serves the port on `127.0.0.1` and
   the phase `not-applied` says so, and a start of an existing one that exposes is refused
   ([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)). The host's display
   is asked for by `--display`, and for a local folder also by `customizations.brood.display`
   ([SEC-host-display-only-where-asked](adr/SEC-host-display-only-where-asked.md)). Before it
   creates or starts a container, it compares `hostRequirements` with the CPUs and memory the engine
   offers, and names a shortfall in a phase
   ([API-host-requirements-checked-not-enforced](adr/API-host-requirements-checked-not-enforced.md)).
2. It lists the containers labelled `brood.workspace`. Where the folder's own container says by its
   label `brood.from-url` that it is of a Git URL, step 1 runs again by the rules of one. A
   container without that label counts as such where `clones.json` names the folder. Brood looks
   such a folder up before step 1, and one with a link on the way to its Definition too
   ([SEC-host-access-asked-each-start §10](adr/SEC-host-access-asked-each-start.md)). The steps of
   step 1 that check the Definition stand once, in `mount_rules::Checking`, for each source. The
   choices a container keeps by its labels, its logins, display, git configuration, folder of
   Claude Code's data, exposed addresses, ports of the host, pairs of `appPort`, and collector's
   port, are read once, by `Kept::read` of the module `labels`; a start of an existing container
   names each that it asks otherwise. One function, `workspace::reconcile`, reconciles an existing
   container with the plan, and returns what it keeps: its logins, its git configuration, the bind
   of git's old copy, what the binds of Claude Code's data need at the start of a stopped
   container, and its display. A start of an existing container and a rebuild each refuse a
   label of the logins or of git it cannot read, such as one that names a profile of an older
   Brood, and name it; a rebuild that names a choice makes it anew. A start of an existing
   container refuses, before anything runs in it, each bind its inspection shows that the module
   `home` lets pass by no rule but as Brood's own mount: for a container labelled
   `brood.claudeData` and the login, Claude Code's folder and each entry at
   its top and the places of that Workspace's own folder of Claude Code's data, so that one of an
   older Brood, which mounted Claude Code's whole folder, is refused until its rebuild; `gh`'s
   `hosts.yml`, the copy of git's configuration of a container from before its volume, and the
   display's cookie of that Workspace in
   Brood's state folder
   ([SEC-home-via-workspace-and-logins §5](adr/SEC-home-via-workspace-and-logins.md)). Brood
   refuses a name another source holds, and starts again the container of the same source where it
   is stopped. For a stopped container with Claude Code's login and its own folder of data, it
   makes the host's folder and that folder's places again once nothing refuses the start, and
   refuses the start by name where an entry of the host's folder it binds is gone or became a
   symbolic link.
3. Between the decision and the steps that bring the plan up, `workspace::final_plan` makes the plan
   final, at a start and a rebuild alike, so that `workspace::bring_up` takes it unchanged. It first
   names what the Definition asks that a start does not act on, `host-network`, and a Git URL's
   `appPort` addresses it does not apply, so that they come before a refusal of Claude Code's data.
   For a new Workspace, it first withholds Claude Code's login under a rootful engine where the
   Definition's remote user is root or named by neither user key, and makes the phase
   `claude-login-withheld`. The module `claude_data` then refuses a folder `<data folder>/<name>`
   whose record `<name>.brood-source` names another source. It creates the Workspace's folder and
   its record. Without Claude Code's login, it mounts the volume `brood-claude-<name>` alone at
   Claude Code's place, which Brood creates before the container and gives to the remote user after
   its start, and binds no host path for it. With it, it reads the names at the top of the host's
   Claude Code folder, refuses a symbolic link among them, creates what the host lacks of the places
   and the settings, and gives the binds over the base, the seed of plugins at
   `/brood/claude-plugins`. `bring_up` names the phases `claude-login-withheld`, `claude-data`,
   `claude-data-kept`, and `claude-data-shared` after those of the logins
   ([OPS-claude-data-kept-per-workspace](adr/OPS-claude-data-kept-per-workspace.md)). Then it
   pulls the image where the engine lacks it. For a Definition with
   `build`, the module `build` sends the context as a tar archive, less what its `.dockerignore`
   leaves out, and builds it with the classic builder and the arguments and target. The image is
   `brood-build:<hash>` of the Dockerfile, the context, the arguments, and the target, built only
   where the engine lacks that tag. A clone in the volume reads its `.dockerignore` first, then
   its context through a helper container, as the engine streams it, keeping nothing of what is
   left out, and refusing a symbolic link on the way and a hard link to a file left out; a
   Definition from a Git URL reads nothing outside its clone
   ([ARC-images-built-from-dockerfile](adr/ARC-images-built-from-dockerfile.md)). Then it installs
   the Definition's Features into a derived image through the module `features`
   ([ARC-features-fetched-and-committed](adr/ARC-features-fetched-and-committed.md)). For a
   host folder on Linux, under a rootful engine or rootless Podman, the remote user first takes
   the host user's IDs there, by the script of the module `ids`; under rootless Podman the
   Workspace then runs in the user namespace `keep-id`
   ([ARC-host-ids-for-remote-user](adr/ARC-host-ids-for-remote-user.md)). Before it
   creates or starts the container, it creates a missing host folder of a login with the mode
   `0700`, so that the engine does not create it as root, and a missing `hosts.yml` of `gh`, empty,
   with the mode `0600`. A new container whose choice of git is not `none` is refused first where a
   volume `brood-git-<name>` without the label `brood.source` exists. The module `git_config` writes
   the volume anew, each folder `0755` and each file `0644`: for each new container, a rebuild's
   once the old container is gone, and at each start of a stopped one; a rebuild to `none` removes
   it. A stopped container without such a volume of Brood's own starts with what it has, and the
   phase `not-applied` says so. For a container from before the volume, which its bind under
   `brood/git` tells, it writes that copy on the host instead, `0700` and `0600`
   ([SEC-git-config-in-a-volume](adr/SEC-git-config-in-a-volume.md)). Then it runs
   `initializeCommand` on the host, for a Git URL only on request
   ([SEC-lifecycle-and-host-commands](adr/SEC-lifecycle-and-host-commands.md)). It
   creates a container with
   the Definition's mounts, user, environment, and working directory, the run arguments of the
   named list
   ([API-run-args-named-or-refused](adr/API-run-args-named-or-refused.md)), and the labels
   `brood.workspace`, `brood.source`, `brood.logins`, `brood.git`, `brood.from-url`, and
   `devcontainer.metadata`, and where they apply `brood.app-ports`, `brood.host-ports`,
   `brood.collector-port`, `brood.claudeData`, `brood.display`, and `brood.exposed`. Given the
   display, the module
   `display` adds the host's Wayland socket, X11 display with a cookie of its own, and GPU. Before
   the create, it asks the engine
   which folders of `gh`'s target the image lacks, of a container of the image alone that mounts
   nothing and never starts; the engine makes them as root at the start,
   so right after the start Brood gives them to the remote user, before any process of the user
   runs, and leaves the owner of `hosts.yml` as it is
   ([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)).
   Where one of its mounts binds a host path and the engine reports SELinux, the container, and
   a helper that clones into a host folder, get the security option `label=disable`
   ([SEC-selinux-off-and-no-relabel](adr/SEC-selinux-off-and-no-relabel.md)).
   Then it starts it.
4. The module `after_start` of `brood-api` takes the steps after the start: it places the Brood
   Server as for `brood ping`, and `brood-client` runs the Handshake.
5. Unless `--no-gh` or the setting `start.gh` says otherwise, and where the login shell finds no
   `gh`, the module `host_copy` of `brood-core` has the host's `curl` load the latest release into
   the host's cache, unless it is there, and checks its SHA-256. It takes the first `curl` of
   `PATH` that lies outside the home, link resolved, and none without a home
   ([SEC-home-via-workspace-and-logins §7](adr/SEC-home-via-workspace-and-logins.md)). The module
   `gh` places the binary as root. Where such a copy is at hand, the module `features` left a
   Feature for `gh` out of the image, and one for Claude Code alike
   ([OPS-programs-current-from-host-copies](adr/OPS-programs-current-from-host-copies.md)).
6. Unless `--no-claude` or the setting `start.claude` says otherwise, the module `claude` of
   `brood-client` asks the login shell
   for `claude`. Where it finds none, the module `host_copy` has the host's `curl`
   load Anthropic's release into the host's cache, unless it is there, and checks its SHA-256.
   `brood-client` writes it into the Workspace, where it installs itself as the Workspace's user.
   Without such a copy, Anthropic's installer runs there, with `curl` or `wget` and `bash`
   ([OPS-programs-current-from-host-copies](adr/OPS-programs-current-from-host-copies.md)).
7. The module `lifecycle` of `brood-api` runs the create commands through the Brood Server until
   the file `/var/lib/brood/created` records them, then `postStartCommand` on each start.

`brood up <git-url>` comes first to the clone, then goes on as above:

1. `brood-core` names the Workspace after the URL's last path segment, and refuses a name another
   source holds before it clones.
2. It creates the volume `dc-projects` where it is missing. A helper container of the pinned git
   image, with the volume mounted, runs `git clone` as root, and is removed. A subfolder that
   exists is reused; git's message ends a clone that fails.
3. A container of the same image, created but never started, reads the Definition from the
   volume through the engine's archive API. It stats each part of the path first, and refuses a
   symbolic link on the way, here and for the lockfile and a build's files
   ([SEC-url-sources-read-within-clone](adr/SEC-url-sources-read-within-clone.md)).
   `${localWorkspaceFolder}` ends it here.
4. The Workspace mounts the volume with the subpath `<name>`. After the first start of a fresh
   clone, an exec as root gives the clone to the remote user.

With `--into <folder>`, or the setting `start.cloneInto`, the helper mounts that host folder and
runs as the host's user, or as root under a rootless engine, whose root is the host's user. The
Workspace then mounts the clone's folder as it does a local one's. No file of the clone is read
through a symbolic link, and a build reads nothing outside it.

`brood daemon`
([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)):

1. The module `daemon` of `brood-cli` makes its directory, `$XDG_RUNTIME_DIR/brood/` or
   `/tmp/brood-<uid>/`, with the mode `0700`, and refuses one of another owner or mode. It takes
   the lock `daemon.lock` there, so that a second start ends at once, and listens on
   `daemon.sock`.
2. The `Holder` of `brood-api` finds the running Workspaces every three seconds and holds the
   forwards of each through the holder of `brood-client`, and the host's ports each one reaches.
3. A client sends one line, `status` or `stop`, and reads the daemon's process id, version, and
   forwards as one line of JSON. On `stop`, the daemon answers and ends, which closes every host
   port.
4. `brood up` and `brood forward` start it where none of their version answers: `brood daemon`
   in a session of its own, its output in `daemon.log`. They wait up to ten seconds for its
   answer. A daemon of another version is stopped first. `brood forward` then prints the
   daemon's forwards of its Workspace as they come and go, until the Workspace stopped.
5. `brood serve` starts the daemon too, and shows its forwards, asked once a second, and none
   while no daemon answers, as after `brood daemon stop`. The daemon alone holds forwards: where
   it does not start, `brood serve` and `brood forward` hold none, and say so.
6. The daemon answers each client on a task of its own.

`brood serve`:

1. `brood-api` binds `127.0.0.1` on the port given or a free one, makes a token of 128 random
   bits from `/dev/urandom`, and `brood` prints the UI's URL with it.
2. A request passes only with the token, without a foreign `Origin`, and with the server's own
   `Host`. The first page sets the token as an `HttpOnly` cookie named after the port, which the
   page's own requests and WebSockets carry. No response may be framed by another page.
3. The stream of the Workspaces asks the engine once a second, and sends the list when it changed.
4. A terminal's WebSocket opens the Exec Tunnel as `brood shell` does, and joins its bytes and
   resizes to the terminal of the Brood Server. Its shell starts in the Workspace's folder. With
   `claude=true` the terminal runs Claude Code there, as `brood claude` does; with `session=<id>`
   it attaches to a terminal Session, as `brood attach` does, and with `watch=true` too it
   watches one. Its first message names the Session. Selecting a Workspace opens
   the shell the page opened there before, or a new one; the page keeps the id of that shell.
   The column of Sessions lists them through `ListSessions`, and opens a terminal there or a
   process Session on a WebSocket of its own, shown in the tab Run. Closing the page detaches.
5. The start stream calls `start_steps::start` of `brood-core`, which `brood up` calls too, and
   forwards each `Phase` it reports as it begins. It then calls `after_start`, as `brood up` does,
   which places the server, installs `gh` and Claude Code, and runs the lifecycle commands. The chat
   starts Claude Code as a process Session by `run_session` and attaches to it by `attach_process`
   as the writer of its input
   ([API-chat-holds-one-restartable-claude](adr/API-chat-holds-one-restartable-claude.md)). The
   endpoints for the
   files call `list_dir` and `show_file_up_to`, and an upload calls `write_file`
   ([API-uploads-written-into-workspace](adr/API-uploads-written-into-workspace.md)). The
   settings dialog changes `settings.json` through the endpoints of `settings`.
6. The list of the Workspaces shows each forward, with its host port, label, and protocol, or
   its error, as the daemon reports them. The API holds no forward itself.
7. Where `--otlp`, `OTEL_EXPORTER_OTLP_ENDPOINT`, or the setting `telemetry.otlp` name a
   collector, the module `telemetry` of `brood-api` exports over OTLP from the SDK's threads, by the
   protocol and to the signals that `settings::Kept::telemetry` of `brood-core` reads of the
   settings and their variables. A task reads the settings every 2 seconds, within the Tokio
   runtime that the client of gRPC needs, and a change of them ends the export and begins the next
   one
   ([API-settings-file-with-program-keys](adr/API-settings-file-with-program-keys.md),
   [OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)). A layer makes a
   span of each request, and the start stream one with its phases as events. One task reads the
   counts of `usage` at least every 10 seconds. Another follows each running Workspace: the engine's
   log stream, resumed after a stop, and after a pause of the logs from the line not sent, and each
   process Session found running, looked for every 2 seconds, and after a failed connection at a
   wait that doubles up to a minute, through a watcher on a tunnel of its own. A Session the API
   starts, detached as the chat's Claude Code or with a prompt, is read from its start. One function
   of `telemetry`, `export_session`, claims and watches a Session for the export, by
   `observe_process` of `brood-client`, a watcher that leaves the Session's exit to its clients
   from its start, so that the export never decides when the Brood Server lets a Session go
   ([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md),
   [API-chat-holds-one-restartable-claude §4](adr/API-chat-holds-one-restartable-claude.md)).
8. Ctrl-C ends it. It then waits at most two seconds for the engine and the daemon, and names the
   running and paused Workspaces and the daemon, which run on, with the command that ends each.

The software in a Workspace sends telemetry of its own by variables of its container. The module
`settings` of `brood-core` makes them of the settings for `brood up`, `brood rebuild`, and the API
alike, where telemetry is on, to the same collector as `brood serve`. A collector on the host's
loopback becomes `http://localhost:<port>` of the container, and `workspace::spec` records that port
in the label `brood.collector-port`, which the brood daemon holds as a host port. It puts the
variables into a new container beside those of the Definition, which win
([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)).

`brood rm <name> [--force]` finds the Workspace by its label. Unless `--force` is given, the guard
`ending` of `brood-core` has the Sessions of a running one listed through a tunnel, and the CLI asks
on a terminal, or refuses elsewhere, where any runs. `ending` refuses too where they cannot be
listed: in a paused Workspace, or where the Brood Server is not reached or does not answer within 10
seconds; each UI adds its own option to the reason, `--force` or `force=true`. Then, where the
Workspace has a folder of Claude Code's data, the CLI asks on a terminal whether to remove that
folder too, and keeps it on an empty answer or where no terminal asks; `--claude-data keep|remove`
answers ahead. The module `removal` of `brood-core` then chains the steps once for both UIs. It
removes the container through the Backend, which keeps the volume `dc-projects` and the derived
images, and clears the file of the current Workspace, which the caller's env closure names, where it
names this one, and the display's cookie in the state folder those variables name. It then removes
the volume `brood-git-<name>` where it bears the label `brood.source`, without a question; a fault
is said, and stops nothing else. Once the container is gone, on `remove`, it removes that folder,
and the volume `brood-claude-<name>` where Brood's label marks it. A folder that cannot be removed
is an error that names what went: `brood rm` exits non-zero with it, and the API answers `500`. The
API's `DELETE` does the same with `force` and `claudeData`. `brood claude-data ls` and `rm`, and the
module `claude_data` of `brood-api`, list the kept folders with their Workspace or none, and remove
one whose Workspace is gone through `removal` too
([OPS-claude-data-kept-per-workspace](adr/OPS-claude-data-kept-per-workspace.md),
[ARC-start-removal-steps-shared](adr/ARC-start-removal-steps-shared.md)).

`brood stop <name> [--force]` asks and refuses in the same way. `workspace::stop` of `brood-core`
then stops the container through the Backend, and keeps it and the file of the current Workspace.
The API's `POST` on `stop` does the same with `force`
([API-workspace-stop-keeps-container](adr/API-workspace-stop-keeps-container.md)).

`brood rebuild <name> [--no-cache] [--force]` asks and refuses in the same way. The module `rebuild`
of `brood-core` then reads the old container's choices by `Kept::read`, and carries over what
`Kept::again` names of them, the logins, git configuration, and display; the list of Workspaces
reports the same as `again` for the web UI's start where the container is gone. It plans its source
by the steps of a start, and brings it up by `workspace::final_plan` and `workspace::bring_up`, the
steps after the refusals of a start, as a new Workspace whatever state the old container is in. The
request of a rebuild holds no mark of one: what differs reaches those steps as
`workspace::Replacing`, the old container, the images set aside, and its display. The label
`brood.from-url` tells a Git URL's clone in a host folder from a folder the user named, which needs
no permission for the host. A new container is made by four steps of `workspace`, in order.
`prepare_image` makes the image, the security option of the host binds, and holds an old container
that writes its clone on the host still. `prepare_volumes` judges the container's mounts once more
by the rules of a mount from the host, then creates the volumes `brood-git-<name>` and
`brood-claude-<name>` where the new container mounts them, each with the label `brood.source`, so
that the engine makes neither without it. `replace_old` creates a container like the new one on
trial and without the Workspace's labels, and removes both it and the old one; where it or the
volumes fail, the old container held still runs on. `create_new` writes git's configuration into its
volume, or removes the volume where the new one has none, forgets the old display, and creates the
new one. With `--no-cache`, the module `aside` moves the tags of its images to names under
`brood-replaced` meanwhile, and back where the rebuild fails. The API's `POST` on `rebuild` does the
same with `force`, and answers with the messages of a start, one a line. The new container takes up
the Workspace's folder of Claude Code's data, or its volume, as the old one had it
([API-workspace-rebuilt-from-its-definition](adr/API-workspace-rebuilt-from-its-definition.md)).

Every command that acts in a Workspace's container finds it through `workspace::resolve` of
`brood-core`, directly, through `session::connect`, or through `target` of `brood-cli`. Given an
argument, it takes the container of the Workspace of that name, otherwise the argument as a
container's name or id. Given none, it takes the current Workspace's
([ARC-record-labels-in-one-module](adr/ARC-record-labels-in-one-module.md)).
`brood stats` alone, given none, shows every running Workspace.

`brood forward [<name>]`
([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)) takes its argument
so. It refuses a container that is no Workspace, or one that is stopped,
starts the daemon, and prints the daemon's forwards of the Workspace. It holds no forward itself;
with `--host-port`, it holds the host's ports it names until it ends
([SEC-host-ports-allowed-per-start](adr/SEC-host-ports-allowed-per-start.md)). It
calls `reach_host` of `brood-client` for each, with the calls and the probe of the holder's step 6
below, outside the holder. The daemon alone runs the holder, for each running Workspace; a tunnel
that fails to open is tried again:

1. The holder reads `forwardPorts`, `portsAttributes`, and `otherPortsAttributes` from the
   container's `devcontainer.metadata` label; of several entries, a later one's attributes of a
   port win. The ports of `appPort`, from the label `brood.app-ports`, are named as
   `forwardPorts` are, a pair at its host port. A pair whose host port the label `brood.exposed`
   names is served on that address alone, at its host port or not at all
   ([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)).
2. It opens the Exec Tunnel as `brood ping` does, and listens on the host's `127.0.0.1` at each
   port of `forwardPorts`, or at the next free port above a taken one. With `requireLocalPort`,
   a taken port stays closed, named.
3. It calls `WatchPorts`. The Brood Server reads `/proc/net/tcp`, `tcp6`, `udp`, and `udp6`
   once a second, and sends each port that starts or stops listening, or is bound for UDP outside
   the ephemeral range of `ip_local_port_range`, where a client's socket lies. A container on
   the host's own network gets no found port forwarded. The
   holder serves a new port as in step 2, unless its `onAutoForward` is `ignore`, and prints it
   unless that is `silent`. It closes the host port of a found port that no longer listens.
4. A UDP port, found or named with the protocol `udp`, is bound on the host's `127.0.0.1` and
   carried by one call `Datagrams`. Each datagram names its host source; the Brood Server sends
   it from a socket of that source's own, and its answers come back named by the source, which the
   holder sends them to. A source's socket goes after two minutes without a datagram.
5. Each connection a host port accepts becomes a call `Connect`. The Brood Server connects to
   `127.0.0.1`, then `::1`, at the port inside the container, and pumps the bytes each way on
   plain threads. A forward makes it listen on no port.
6. For each port of the label `brood.host-ports`, the holder calls `Listen`. The Brood Server
   listens at that port on the container's `127.0.0.1` and `::1`, and each connection it accepts
   becomes a call `Accept`, which the holder joins to the host's `127.0.0.1` at the same port.
   `WatchPorts` alone passes these listeners by, so that none is served back to the host. It
   records a port from before the bind until the listeners closed. A port of the Workspace's own
   at that number, where `Listen` failed, is found and forwarded as any other. Before `Listen`,
   and again before it dials each connection, the holder sends `GET /_ping` to the host's port.
   An answer `200` with a header `Api-Version` is the container engine's. The holder then ends
   `Listen`, which closes the port's connections, and shows the port with its error
   ([SEC-host-ports-allowed-per-start §6](adr/SEC-host-ports-allowed-per-start.md)). The daemon
   tries it again a few seconds later; `brood forward --host-port` ends with the error.
7. Where a port's `onAutoForward` asks for the browser, the daemon opens the host's browser on
   it once while the container runs.
8. A ping every two seconds tells when the tunnel ended with the Workspace; the listeners close
   then. Ctrl-C ends `brood forward`, and the daemon keeps the forwards.

The Workspaces live only as labels on their containers. Between two runs, state lives in these
places:

- the binary under `/opt/brood/` in each container, the file `/var/lib/brood/created` in a
  container whose create commands succeeded, and the running Brood Server with its socket, lock,
  and process id under `/run/brood/<uid>/`;
- the images built from a Dockerfile, `brood-build:<hash>`;
- the derived images `brood-features:<tag>`, whose label `brood.ids-kept` lists where the remote
  user kept its own UID or GID in place of the host user's, and the Features fetched into the
  volume `brood-features`;
- the clones in the volume `dc-projects`;
- the name of the current Workspace in `$XDG_STATE_HOME/brood/current`, the port of the last
  `brood serve` in `$XDG_STATE_HOME/brood/serve-port`, and the X11 cookie of each Workspace given
  the display in `$XDG_STATE_HOME/brood/display/<name>.xauth`;
- the running `brood daemon`, with its socket, lock, and log in `$XDG_RUNTIME_DIR/brood/` or
  `/tmp/brood-<uid>/`;
- the settings in `$XDG_CONFIG_HOME/brood/settings.json`, and the record of the clones in
  `$XDG_CONFIG_HOME/brood/clones.json`; the profiles of an older Brood in
  `$XDG_CONFIG_HOME/brood/logins/` are not read;
- the copy of the host's git configuration and each git profile's file in
  `$XDG_CONFIG_HOME/brood/git/`, for a container from before the volume of git's configuration;
- each Workspace's folder of Claude Code's data, `<name>/` with its record `<name>.brood-source`,
  in `$XDG_DATA_HOME/brood/claude/` or the folder `claude.dataFolder` names;
- in the engine, the volume `brood-claude-<name>` of Claude Code's data of a Workspace without the
  login, and the volume `brood-git-<name>` of git's configuration of a Workspace with it;
- the host's copies of Claude Code and `gh` in `$XDG_CACHE_HOME/brood/`, which can be deleted.

The host's own logins stay in their folders.
