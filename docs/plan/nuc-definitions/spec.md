# Spec: Brood starts the Dev Container definitions of NUC projects, Features and lifecycle included

## Problem

A NUC project, Brood's own repository among them, describes its container with Features (the
GitHub CLI, `nuc`, Rust), lifecycle commands (`initializeCommand`, `postCreateCommand`,
`postStartCommand`), forwarded ports, `shutdownAction`, and `hostRequirements`. Brood interprets
none of these and refuses such a definition by name. A user can therefore not start a NUC project
with Brood, and a Ticket Workspace (ticket 08 of workspaces-and-agents) would lack the `nuc` its
checks need.

## Solution

`brood up` installs the Features a definition names into an image derived from its `image`, kept
in a cache, without Node.js. It runs the lifecycle commands at the moments the Dev Container
specification names: `initializeCommand` on the host for a local folder, the others in the
container as its user. It forwards the definition's ports to the host's loopback address. It
accepts `shutdownAction` and `hostRequirements` and reports that it does not act on them. At the
end, `brood up` on Brood's own repository starts it, with `gh`, `nuc`, and Rust in the Workspace.

## Existing behaviour

Brood reads the subset of API-brood-interprets-devcontainer-json and refuses every other
property by name; the tests of `brood-devcontainer` and `crates/brood-cli/tests/workspaces.rs`
pin that refusal, and it stays for every property this spec does not add. The start of a
Workspace, its labels, the shared logins, the clone of a Git URL, and the native install of Claude
Code stay as they are; a definition without Features starts from its `image` as today.

## Goals served

- G-3 and G-4: a folder or a Git URL starts from its definition, Features and lifecycle included.
- G-11: a Dev Container without NUC starts all the same.
- G-13: a property Brood still does not interpret is refused by name.
- G-9 and G-10, through ticket 08 of workspaces-and-agents, which this spec unblocks.

## User stories

1. As a developer, I want `brood up` to install the Features my definition names, so that my
   Workspace has the tools VS Code would give it.
2. As a developer, I want a second Workspace of the same definition to start from the image the
   first one built, so that Features are installed once.
3. As a developer, I want Features pinned by my `devcontainer-lock.json` to install at those
   digests, so that every Workspace gets the same code.
4. As a developer, I want the lifecycle commands of my definition to run when VS Code would run
   them, so that hooks, toolchains, and settings are in place.
5. As a developer, I want a Git URL's definition never to run a command on my host unless I allow
   it, so that a cloned repository cannot reach my machine.
6. As a developer, I want the ports my definition forwards to reach my host's loopback address, so
   that I open a server of the Workspace in my browser.
7. As a developer, I want `brood up` on Brood's own repository to start it, so that I work on
   Brood with Brood.

## Implementation decisions

- A Feature comes only from an OCI registry, by a reference such as `ghcr.io/<owner>/<id>:<tag>`.
  A local Feature or a tarball URL is refused by name.
- `brood` holds no TLS library, so it downloads nothing over HTTPS itself. A Feature reaches Brood
  the way a Git URL does: a short-lived helper container of a pinned image fetches it into a
  volume, and Brood reads it through the engine's archive API. The first ticket decides the
  helper and records it in a proposed ADR.
- The derived image is built through the Backend from the definition's `image`, one layer per
  Feature, with each Feature's `install.sh` run as root and its options as variables. Its tag is
  derived from the base image and the resolved Features, so that an equal definition finds it
  again. The first ticket decides between a commit of a container and the engine's build.
- The order follows `dependsOn` and `installsAfter`, with the definition's
  `overrideFeatureInstallOrder`. A Feature property Brood does not interpret, such as `privileged`
  or `entrypoint`, refuses the definition by name.
- `devcontainer-lock.json`, where it exists, gives each Feature's digest. Without it, a tag
  resolves at the time of the build.
- Lifecycle commands take the three forms of the specification: a string run by a shell, an array
  run without one, and an object whose entries run in parallel. `onCreateCommand` and
  `postCreateCommand` run once per container, `postStartCommand` at each start, in the container
  as the Workspace's user, through the Brood Server.
- `initializeCommand` runs on the host only for a local folder. For a Git URL, `brood up` refuses
  it unless `--allow-host-command` asks for it.
- A forwarded port is served by `brood` on the host's loopback address and carried through the
  Exec Tunnel. The Brood Server connects to the port inside the container and listens on none,
  which keeps API-grpc-over-exec-tunnel §2. Which process holds the forwards is the ticket's
  decision.
- `shutdownAction` and `hostRequirements` are accepted and not acted on; `brood up` names them.

## Testing decisions

- The model's parts (references, options, order, lock digests, the three command forms) are tested
  in `brood-devcontainer` and `brood-core` without an engine, after the pattern of their tests.
- Each ticket that reaches the engine adds an `#[ignore]` integration test that builds a small
  public Feature, runs a lifecycle command, or forwards a port, on the runner's Docker.
- The last ticket starts Brood's own repository in the integration job and checks `gh`, `nuc`, and
  `cargo` in the Workspace.

## Out of scope

- Local Features and Features from tarball URLs.
- `updateContentCommand`, `postAttachCommand`, `waitFor`, and the other properties NUC does not
  use; each stays refused by name.
- Stopping a Workspace, which `shutdownAction` would steer.
- Building images from a `Dockerfile` or Docker Compose.

## ADR impact

Binding: API-brood-interprets-devcontainer-json, whose subset grows by an ADR that supersedes it
(its clause 6); API-grpc-over-exec-tunnel and its protocol version, which forwarded ports change;
ARC-crates-with-local-api; ARC-git-urls-cloned-by-helper, whose helper pattern the Features follow;
SEC-claude-config-shared-by-default; OPS-claude-installed-by-official-installer. New proposed ADRs
come with the tickets: how a Feature is fetched and built, how lifecycle commands and the host
command run, and how ports are forwarded.
