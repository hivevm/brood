# Brood — Agentic Environment for NUC

[![Checks](https://github.com/hivevm/brood/actions/workflows/checks.yml/badge.svg)](https://github.com/hivevm/brood/actions/workflows/checks.yml)
[![Release](https://img.shields.io/github/v/release/hivevm/brood?include_prereleases&sort=semver)](https://github.com/hivevm/brood/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

**Brood** is named after the brood of a bee colony: the combs in which the next generation grows,
many cells side by side, each tended on its own. Brood does the same for Dev Containers: it runs
many of them side by side, one per piece of work, and drives each one, and the coding agents
inside it, from one CLI and UI. It is the agentic environment for
[NUC](https://github.com/hivevm/nuc), and works with Dev Containers without NUC too. The name
follows the beekeeping vocabulary of the HiveVM family.

The work is driven by a written **specification**
([`docs/SPECIFICATION.md`](docs/SPECIFICATION.md)) and **Architecture Decision Records**
([`docs/adr/`](docs/adr/)), so intent and the reasoning behind every structural choice stay
explicit and reviewable.

> For agent instructions, see [`AGENTS.md`](AGENTS.md), the single source of truth for all coding
> agents.

## Overview

Brood starts and drives many Dev Containers side by side, one per piece of work, from local
folders or Git URLs. It is a Rust tool: the CLI `brood`, and a web UI that `brood serve` offers.
Into each container it places a small **Brood Server** and talks to it over gRPC through the
standard streams of `docker exec`, so the container needs no open port and no access to the host's
engine. Terminals, files, processes, and Claude Code sessions run over that tunnel. Brood works
with any Dev Container. It reads `devcontainer.json` itself, a subset that grows, and needs no
Node.js.

It is for teams that build software with coding agents, above all NUC projects that work one
ticket per container. The full problem statement and goals live in
[`docs/SPECIFICATION.md`](docs/SPECIFICATION.md), the vocabulary in
[`docs/GLOSSARY.md`](docs/GLOSSARY.md).

## Prerequisites

- [VS Code](https://code.visualstudio.com/) with the
  [Dev Containers](https://marketplace.visualstudio.com/items?itemName=ms-vscode-remote.remote-containers)
  extension, or any DevContainer-compatible IDE
- Docker / Podman (rootless) available on the host
- Outside the Dev Container: bash 4.4 or later for the checks
  ([NUC-checks-are-bash §1](docs/adr/NUC-checks-are-bash.md)), which macOS does not ship, and
  [`nuc`](https://github.com/hivevm/nuc-tools/releases) for the git hooks
  ([NUC-hooks-run-nuc](docs/adr/NUC-hooks-run-nuc.md))

## Getting Started

1. Open the repository in VS Code and choose **Reopen in Container**. The Dev Container and the
   preconfigured agent extensions build automatically, and the container enables the repository's
   git hooks with the merge settings they rely on ([Git hooks](CONTRIBUTING.md#git-hooks)). Working
   outside the container? Run the three commands listed there yourself, once per clone.
2. Authenticate your coding agent inside the container (for Claude Code: `claude login`).
3. Start working with the agent. Drive the work from the specification and the ADRs.

## Build, Test & Run

<!-- Fill in once the toolchain is chosen. This section is the single source for
     build/test/lint/run commands; both humans and agents rely on it, and the rule file names
     it. -->

All of them run through `scripts/check-build.sh`, and the tests against a real container engine
through `scripts/check-integration.sh`, which skips where no engine answers, as in the Dev
Container ([OPS-rust-workspace-with-cargo](docs/adr/OPS-rust-workspace-with-cargo.md)).

- **Build:** `cargo build --workspace --locked`
- **Test:** `cargo test --workspace --locked`; with an engine,
  `cargo test --workspace --locked -- --ignored` through `scripts/check-integration.sh`
- **Lint:** `cargo fmt --all --check` and
  `cargo clippy --workspace --all-targets --locked -- -D warnings`
- **Run:** `scripts/build-server.sh`, then
  `BROOD_SERVER_DIR=target/brood-server cargo run -p brood-cli -- ping <container>`
- **Release archive:** `scripts/build-release.sh <version>`, under `target/dist/`

A release on GitHub holds one archive for x86_64 Linux: `brood`, linked static, with the Brood
Server for x86_64 and aarch64 containers beside it. Check and unpack it:

```console
$ sha256sum -c SHA256SUMS
$ gh attestation verify brood-0.1.0-x86_64-unknown-linux-musl.tar.gz --repo hivevm/brood \
    --signer-workflow hivevm/brood/.github/workflows/release.yml --source-ref refs/heads/main
$ tar -xzf brood-0.1.0-x86_64-unknown-linux-musl.tar.gz
$ ./brood-0.1.0/brood --version
```

`brood` finds its servers in `brood-server/` beside it, so keep the folder whole when moving it.

## Usage

<!-- Once there is something to use, show how to use the built software: the primary commands or
     API, a minimal example, and the expected output. Keep build/test/run mechanics in the section
     above; this section is about using the result, not producing it. -->

`brood` needs a container engine with a Docker-compatible API on the host, such as Docker or
Podman, reached through `DOCKER_HOST` or the default socket, and the Brood Server binaries in a
directory `brood-server/` beside it, or where `BROOD_SERVER_DIR` points.

`brood up <folder>` reads the folder's `devcontainer.json` itself, without Node.js, and starts it as
a Workspace with the Brood Server placed. It understands `name`, `image`, `build`,
`workspaceFolder`, `workspaceMount`, `remoteUser`, `containerUser`, `containerEnv`, `remoteEnv`,
`mounts`, `features`, `overrideFeatureInstallOrder`, `initializeCommand`, `onCreateCommand`,
`postCreateCommand`, `postStartCommand`, `forwardPorts`, `portsAttributes`, `otherPortsAttributes`,
and `runArgs`. It accepts `shutdownAction` and `hostRequirements` and names them as not acted on. It
refuses a definition with any other property, such as `appPort`, by name.

A definition with `build` in place of `image` builds its image from the Dockerfile `dockerfile`,
with the folder `context` (the definition's own by default) sent to the engine, less what a
`.dockerignore` at its root leaves out. `args` and `target` reach the build. A Dockerfile outside
the context is sent with it, and the engine copies it nowhere. A definition from a Git URL sends
nothing outside its clone: a context or Dockerfile beyond it, or a symbolic link on the way in the
volume, is refused. It is built through the engine's API with the classic builder, which Docker and
Podman both run, so syntax only BuildKit reads, such as `RUN --mount`, fails. The image is tagged
`brood-build:<hash>` of the Dockerfile, the context, the arguments, and the target; a later `brood
up` with the same inputs starts from it without a build. Features install on top of it.

`runArgs` takes five flags of `docker run`, as `--flag=value` or as two elements: `--add-host
<name>:<address>`, the address an IP address or `host-gateway`; `--network host`; `--pids-limit`;
`--hostname`; and `--tmpfs <path>[:mode=<octal>,size=<size>]`, which is `noexec`, `nosuid`, and
`nodev` as with `docker run`. Brood refuses any other flag by name. A Workspace on the host's
network starts, and `brood up` names it in the phase `host-network`: it reaches each port on the
host's loopback. A tmpfs in `mounts` takes `tmpfs-mode` and `tmpfs-size`.

- `features` names Features from an OCI registry with their options, such as
  `ghcr.io/devcontainers/features/github-cli:1`. Brood installs them and their dependencies in
  their order into an image derived from `image`, kept for the next Workspace of an equal
  definition. A `devcontainer-lock.json` beside the definition pins their digests. A Feature's
  `capAdd` and `securityOpt` are named and not applied.
- `onCreateCommand` and `postCreateCommand` run once in a new container, `postStartCommand` at
  each start, as the Workspace's user. `initializeCommand` runs on the host for a local folder,
  and for a Git URL only with `--allow-host-command`. The host's logins reach a Git URL's
  Workspace only with `--share-logins`.
- On a Linux host with a rootful engine, the Workspace's user takes the host user's UID and GID
  in the derived image, so that it writes into the bound folder and git takes the repository as
  its own.
- `brood forward [<name>]` serves the `forwardPorts` on the host's `127.0.0.1` at the same ports,
  until it is stopped or the Workspace stops. It serves a port a process in the Workspace starts
  to listen on too, within a second or two, and closes it when it stops. A host port that is
  taken falls back to the next free one, unless `requireLocalPort` is set. `portsAttributes`
  gives a port a `label` and a `protocol`, or `onAutoForward: ignore` keeps it closed and
  `silent` serves it unannounced. A UDP port a process binds is served as UDP, and so is a port
  of `forwardPorts` whose `protocol` is `udp`, a value Brood adds to the specification's. A UDP
  port in the container's ephemeral range, 32768 to 60999 by default, is taken for a client's
  and found by no holder; name it in `forwardPorts` to forward it. A container on the host's own
  network gets no found port forwarded, since its ports are the host's already.
- The forwards outlive `brood`: `brood up` and `brood forward` start a `brood daemon` in the
  background where none runs, which holds the forwards of every running Workspace until
  `brood daemon stop` or the host's restart. `brood forward` then shows the daemon's forwards of
  its Workspace, and Ctrl-C leaves them held. `brood daemon status` lists them all, and
  `brood serve` starts it too and shows them. Its socket lies in `$XDG_RUNTIME_DIR/brood/`, or in
  `/tmp/brood-<uid>/`. The daemon alone holds forwards: where it cannot start, no port is
  forwarded, and `brood forward` and `brood serve` say so.

The Workspace is named after the folder and lies at `/workspaces/<name>`. `brood ls` lists the
Workspaces, and `brood use <name>` makes one current:

```console
$ brood up ~/src/brood
workspace: brood
source:    /home/me/src/brood
container: 3f2a9c81d0e4 (created)
folder:    /workspaces/brood
user:      vscode
server:    brood-server 0.1.0
$ brood ls
  NAME   STATE       SOURCE
  brood  running     /home/me/src/brood
$ brood use brood
current workspace: brood (running)
```

`brood rm <name>` removes a Workspace's container with all it runs. Its clone in `dc-projects`
or its host folder stays, so that `brood up` brings it back. Where Sessions run in it, `brood rm`
lists them and asks on a terminal, and refuses elsewhere; `--force` removes it all the same. A
Workspace that was current is no longer.

`brood up` reports each step on standard error as it begins: cloning, pulling or building the
image, creating and starting the container.

`brood up <git-url>` clones the repository into the volume `dc-projects`, at `dc-projects/<repo>`,
and starts it from there at `/workspaces/<repo>`. The Workspace's mount holds its own clone alone.
A clone made before is reused as it is, without a fetch. `brood up <git-url> --into ~/src`
clones into `~/src/<repo>` on the host instead, and starts that as a local folder. A short-lived
container of a pinned git image clones, so the host needs no git. Private repositories, branches,
and removing a clone are not supported yet
([ARC-git-urls-cloned-by-helper](docs/adr/ARC-git-urls-cloned-by-helper.md)).

The Workspace of a local folder shares the host's logins of Claude Code and `gh`: one login
serves them all. `brood up` mounts the host's `~/.claude` and `~/.config/gh` into the container,
at the place the definition's `CLAUDE_CONFIG_DIR` and `GH_CONFIG_DIR` name, or at
`/brood/claude` and `/brood/gh` with those variables set. A definition that mounts one of them
itself, as a NUC project does with `~/.claude`, keeps its mount. `brood up` creates a missing host
folder, and refuses a definition that would hide a login, such as one setting
`CLAUDE_CONFIG_DIR` in `remoteEnv`. Every agent in such a Workspace can read these credentials.

A Git URL's new Workspace gets none of them, unless `brood up --share-logins` asks for them; read
its definition first. Without the option, `brood up` refuses a definition of a Git URL that mounts
a login folder itself, or a folder that holds one, such as the home folder, and one that reads a
login's variable such as `GH_TOKEN` by `${localEnv:...}`. A login made in such a Workspace stays
in its container. A definition of any source that mounts the container engine's socket is refused
([SEC-logins-shared-with-local-sources](docs/adr/SEC-logins-shared-with-local-sources.md)). A
Workspace keeps the mounts it was created with until its container is removed and brought up
again.

Given no container, `brood ping`, `brood restart-server`, `brood shell`, `brood exec`, and
`brood claude` act on the current Workspace.

`brood ping <container>` places the Brood Server into a running container and prints what its
Handshake reports, for example:

```console
$ brood ping my-dev-container
server:   brood-server 0.1.0
protocol: 4
os:       Debian GNU/Linux 12 (bookworm) (x86_64)
user:     vscode
pid:      214
sessions: 0
time:     412 ms
```

The Brood Server keeps running in the container after `brood` ends, and every later command
reaches the same one, through a relay on a Unix socket under `/run/brood/` that only its user
enters. It opens no network port. When an upgraded `brood` meets a running server of another
protocol, it names both versions and refuses. `brood restart-server [<container>]` then ends that
server, with its Sessions, which it names where the server speaks this protocol, and starts the
one of this `brood`
([API-server-relay-and-stop-byte](docs/adr/API-server-relay-and-stop-byte.md)):

```console
$ brood restart-server my-dev-container
ending brood-server 0.1.0 (protocol 4) and its 1 Session(s)
started brood-server 0.2.0 (protocol 5, pid 388)
```

`brood shell <container>` opens an interactive terminal in a running container: the login shell
of the container's user, on a pseudo-terminal that follows the size of the local one. `brood`
ends with the shell's exit status.

The terminal is a Session, which runs on when `brood` ends. Ctrl-P Ctrl-Q detaches on purpose,
and so does a closed terminal. A lost connection is opened again for up to 30 seconds, and the
output that came meanwhile follows; after that, `brood` detaches. `brood sessions` lists the
Sessions of the container, and `brood attach <id>` brings one back, with the last 1 MiB of what it
printed meanwhile and its screen redrawn. One client at a time writes; a second attach takes the
Session over, and the first is told so. `brood attach --watch <id>` watches a Session without
typing into it, and any number of clients may watch. `brood kill <id> [--signal <name>]` ends a
Session without attaching to it, with SIGTERM unless another signal is named. `--detach-keys`, or
the variable `BROOD_DETACH_KEYS`, sets other detach keys in `docker`'s form, such as `ctrl-x,x`
([API-sessions-resume-where-stopped](docs/adr/API-sessions-resume-where-stopped.md)):

```console
$ brood shell
… Ctrl-P Ctrl-Q
detached from Session 1; `brood attach 1` attaches to it again
$ brood sessions
  ID  KIND      STATE       ATTACHED  WATCHERS  STARTED  COMMAND
   1  terminal  running     no               0       4m  (login shell)
$ brood attach 1
```

`brood exec <container> -- <command>` runs a command in the container without a terminal. Its
output goes to `brood`'s standard output and error, `brood`'s input to its input, and `brood` ends
with its exit status:

```console
$ brood exec brood -- sh -c 'echo out; echo err >&2; exit 3'
out
err
$ echo $?
3
```

The command is a Session too, and runs on when `brood` ends. Ctrl-C reaches it as `SIGINT`.
`SIGTERM`, `SIGHUP`, or a connection lost for 30 seconds detach `brood` from it, and
`brood attach <id>` prints later what it printed meanwhile and ends with its status.
`brood claude -p` is such a command.

A `brood` that did not see its Session end never ends with 0, so that a script does not take it
for success: a signal ends it with 128 and the signal's number, a lost connection or a takeover
with 1. Only Ctrl-P Ctrl-Q, a detach on purpose from a terminal, ends it with 0.

`brood up` installs Claude Code natively, without Node.js, where the Workspace's user lacks it. It
runs Anthropic's own installer (`https://claude.ai/install.sh`, channel `stable`) as that user,
which needs `bash` and `curl` or `wget` in the image. Where the image lacks them, `brood up` names
the reason and starts the Workspace all the same; `--no-claude` skips the install
([OPS-claude-installed-by-official-installer](docs/adr/OPS-claude-installed-by-official-installer.md)).

`brood claude` starts Claude Code in the Workspace's folder, interactively in a terminal.
`brood claude -p "<prompt>"` runs it headless, prints its result, and ends with its status.
Arguments after `--` go to Claude Code. `brood` starts it through the user's login shell, from its
`PATH` or from `~/.local/bin`, where the installer puts it.

`brood serve` starts the web UI on `127.0.0.1` and prints its URL with a one-time token. It lists
every Workspace with its state, kept live, and starts new ones from a folder or a Git URL. For
the one selected it opens a terminal, runs Claude Code interactively or with a prompt, shows
its files read-only, and lists its Sessions to open again. The UI uses
only the local API of `brood serve`, which any other client can use too, as
[`docs/API.md`](docs/API.md) describes:

```console
$ brood serve
brood serve: open http://127.0.0.1:41873/?token=3f9c…e21a
```

Open work, when there is some, is planned under `docs/plan/`.

## Template

- **Template release:** v0.12.1 — the release of [NUC](https://github.com/hivevm/nuc) this
  repository carries; a project moves the line when it takes up a later one
  ([NUC-releases-are-semver-tags §5](docs/adr/NUC-releases-are-semver-tags.md)).

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the workflow (specification- and ADR-driven, small
reviewable changes), the project layout, the Dev Container, the coding agents, the git hooks, the
integration branches, and the repository settings, and [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md)
for the community standards we expect of everyone taking part. Security issues: please follow
[`SECURITY.md`](SECURITY.md) instead of opening a public issue.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT License](LICENSE-MIT), at your option. Unless you explicitly state otherwise, any contribution
intentionally submitted for inclusion in Brood, as defined in the Apache-2.0 license, is dual
licensed as above, without any additional terms or conditions.
