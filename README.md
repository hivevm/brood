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

- **To use Brood:** a Linux host on x86_64, and a container engine with a Docker-compatible API:
  Docker, Podman, or Kiri, rootless or not.
- **To develop Brood:**
  - [VS Code](https://code.visualstudio.com/) with the
    [Dev Containers](https://marketplace.visualstudio.com/items?itemName=ms-vscode-remote.remote-containers)
    extension, or any DevContainer-compatible IDE;
  - Docker / Podman (rootless) available on the host;
  - outside the Dev Container: bash 4.4 or later for the checks
    ([NUC-checks-are-bash §1](docs/adr/NUC-checks-are-bash.md)), which macOS does not ship, and
    [`nuc`](https://github.com/hivevm/nuc-tools/releases) for the git hooks
    ([NUC-hooks-run-nuc](docs/adr/NUC-hooks-run-nuc.md)).

## Getting Started

### Using Brood

1. Download a [release](https://github.com/hivevm/brood/releases), check it, and unpack it. Keep
   the folder whole, since `brood` finds its Brood Servers beside it, and link `brood` into your
   `PATH`.
2. Point `DOCKER_HOST` at your engine's socket where it is not `/var/run/docker.sock`, as for
   rootless Podman: `unix://$XDG_RUNTIME_DIR/podman/podman.sock`.
3. Start a Workspace and run Claude Code in it:

   ```console
   $ brood up ~/src/hello
   $ brood claude hello -p "Run the tests and fix what fails"
   ```

The [handbook](docs/HANDBOOK.md) walks through each step, and through all the rest: Sessions,
several agents side by side, Git URLs and the host's logins, what Brood reads of
`devcontainer.json`, forwarded ports, the web UI, refusals, and upgrades.

### Developing Brood

1. Open the repository in VS Code and choose **Reopen in Container**. The Dev Container and the
   preconfigured agent extensions build automatically, and the container enables the repository's
   git hooks with the merge settings they rely on ([Git hooks](CONTRIBUTING.md#git-hooks)). Working
   outside the container? Run the three commands listed there yourself, once per clone.
2. Authenticate your coding agent inside the container (for Claude Code: `claude login`).
3. Start working with the agent. Drive the work from the specification and the ADRs.

## Build, Test & Run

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
Server for x86_64 and aarch64 containers beside it. The
[handbook](docs/HANDBOOK.md#download-and-check-a-release) shows how to check and install it.

## Usage

`brood up <folder or Git URL>` starts a Dev Container as a Workspace, from its
`devcontainer.json`, and places the Brood Server in it. `brood shell`, `brood exec`, and
`brood claude` run terminals, commands, and Claude Code there as Sessions that outlive `brood`.
`brood serve` offers the same as a web UI:

```console
$ brood up ~/src/hello
workspace: hello
source:    /home/me/src/hello
container: 3f2a9c81d0e4 (created)
folder:    /workspaces/hello
user:      vscode
server:    brood-server 0.1.0
$ brood claude -p "Summarise the open TODOs"
$ brood ls
  NAME   STATE       SOURCE
  hello  running     /home/me/src/hello
```

Every command, option, and behaviour is described in the [handbook](docs/HANDBOOK.md); the local
API of `brood serve` in [`docs/API.md`](docs/API.md). Open work, when there is some, is planned
under `docs/plan/`.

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
