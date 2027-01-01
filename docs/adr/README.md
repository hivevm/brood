# Architecture Decision Records

This directory contains all Architecture Decision Records (ADRs) for this project. Accepted ADRs are
**binding** for humans and coding agents alike (see [`AGENTS.md`](../../AGENTS.md) in the repository
root). ADRs derive from the specification in [`docs/SPECIFICATION.md`](../SPECIFICATION.md).

## Mechanics

The rules live in three `NUC-` ADRs.
[NUC-decisions-are-proposed-then-accepted](NUC-decisions-are-proposed-then-accepted.md) decides
when an ADR is written, how it is developed, who flips its status, and that an accepted one is
immutable. [NUC-adrs-are-named-by-category](NUC-adrs-are-named-by-category.md) decides how it is
named, cited, superseded, and indexed. [NUC-base-is-fixed](NUC-base-is-fixed.md) decides the fixed
base. This section carries only the mechanics of the record;
the rules `docs/adr-` hold them.

- **File.** Copy [`template.md`](template.md) to `<CAT>-<slug>.md` and head it
  `# <CAT>-<slug>: <title>`, the category from the [list](#categories). The identifier follows
  [NUC-adrs-are-named-by-category §1](NUC-adrs-are-named-by-category.md).
- **Wording.** The *Decision* and the *Enforcement* follow the writing rule of
  [`AGENTS.md` §4](../../AGENTS.md#4-working-style).
- **Index.** The tables below follow
  [NUC-adrs-are-named-by-category §5](NUC-adrs-are-named-by-category.md). A row lets a reader
  route a change to the decisions that bind it without opening the file.
- **Supersession.** The successor's `Supersedes` field and the old ADR's status line
  `⚪ superseded by <CAT>-<slug>` name each other, as
  [NUC-adrs-are-named-by-category §4](NUC-adrs-are-named-by-category.md) says. One ADR that
  supersedes several shrinks the set an agent reads, while the old files stay until a
  normalization
  ([NUC-decisions-are-proposed-then-accepted §6](NUC-decisions-are-proposed-then-accepted.md)).
- **Normalization.** The rules are
  [NUC-decisions-are-proposed-then-accepted §8](NUC-decisions-are-proposed-then-accepted.md), and
  the order of work is the `normalize` skill, and `nuc remap` moves the references.
- **Citations.** What counts as a citation, and its form in Markdown, is
  [NUC-adrs-are-named-by-category §6](NUC-adrs-are-named-by-category.md).

## Index

**The base:** the template's `NUC-` ADRs in this directory, each named with its blob in
[`NUC.blobs`](NUC.blobs), as `AGENTS.md` is. They bind like any ADR in force, and a project
extends or narrows a clause in an ADR of its own, never edits one
([NUC-base-is-fixed §1](NUC-base-is-fixed.md)).

### Categories

The category of an identifier says what its decision is about
([NUC-adrs-are-named-by-category §2](NUC-adrs-are-named-by-category.md)). The fixed ones:

- **NUC** — the template's own ADRs, reserved to the template repository.
- **SEC** — security.
- **OPS** — build, release, deployment, and operation.
- **API** — interfaces the system offers and consumes, adapters among them.

The project's own follow here, each in the same form with one line on what it holds:

- **ARC** — the shape of the code: its crates, their dependencies, and the paths of a Workspace.

**Status legend:** 🟢 accepted · 🟡 proposed · 🔴 rejected · ⚪ superseded

### Binding

The decisions in force: accepted, and proposed ones that bind the work implementing them. This
is the table a session reads.

| ADR | Title | Applies to | Status |
|-----|-------|------------|--------|
| [API-app-ports-one-tab-each](API-app-ports-one-tab-each.md) | The brood daemon holds every port between host and Workspace, and exposes an `appPort` on the host address it names | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood daemon`, `brood up`, `brood forward`, and `brood serve`, the web UI | 🟢 |
| [API-chat-holds-one-open-claude](API-chat-holds-one-open-claude.md) | The chat of the web UI holds one Claude Code open for its conversation, and switches Remote Control on in it | `crates/brood-client/`, `crates/brood-api/`, the Claude Code endpoint and the terminal endpoint of the API where it starts Claude Code, the Claude chat and the button *Remote* of the web UI | 🟢 |
| [API-chat-holds-one-restartable-claude](API-chat-holds-one-restartable-claude.md) | The chat of the web UI holds one Claude Code open for its conversation, switches Remote Control on in it, and restarts it from the model menu | `crates/brood-client/`, `crates/brood-api/`, the Claude Code endpoint and the terminal endpoint of the API where it starts Claude Code, the Claude chat, its model menu, and the button *Remote* of the web UI | 🟡 |
| [API-container-env-in-remote-env](API-container-env-in-remote-env.md) | Brood resolves `${containerEnv:...}` in `remoteEnv` from the container's own environment when its server starts | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that starts a process in a Workspace | 🟢 |
| [API-container-storage-measured-on-demand](API-container-storage-measured-on-demand.md) | The API measures the disk storage of one container on request, and the web UI repeats that while it shows the container | `crates/brood-core/`, `crates/brood-api/`, the storage endpoints of the API, and the web UI | 🟢 |
| [API-conversations-listed-by-transcript](API-conversations-listed-by-transcript.md) | The API lists a Workspace's conversations with Claude Code with their state, and passes their transcripts on as they are | `crates/brood-api/`, `crates/brood-client/`, `crates/brood-server/`, the conversations of the API, and the Claude chat of the web UI | 🟢 |
| [API-definition-subset-grown-by-adrs](API-definition-subset-grown-by-adrs.md) | Brood interprets devcontainer.json itself, its subset grown by each accepted ADR and by Features, and refuses the rest | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-engine-capacity-shown](API-engine-capacity-shown.md) | The API and the web UI show the engine's CPUs, and the used and free space of the disks that hold its data | `crates/brood-core/`, `crates/brood-api/`, the engine and the disks endpoints of the API, and the web UI | 🟢 |
| [API-foreign-containers-started-stopped-removed](API-foreign-containers-started-stopped-removed.md) | The UI shows the containers Brood did not start, and starts, stops, and removes one of them after a confirmation | `crates/brood-core/`, `crates/brood-api/`, the containers endpoints of the API, and the web UI | 🟢 |
| [API-host-browser-opened-on-request](API-host-browser-opened-on-request.md) | Brood opens the host's browser where a port or a program asks, for http and https alone | `crates/brood-core/src/opener.rs`, `crates/brood-api/`, `crates/brood-cli/`, the brood daemon, and the commands `brood task` and `brood launch` | 🟢 |
| [API-host-folder-reads-bounded](API-host-folder-reads-bounded.md) | Brood gives up a host folder that does not answer within 10 seconds, and runs at most 16 reads of folders at once | `crates/brood-core/src/bounded.rs` and each read of a host folder through it in `crates/brood-core/` and `crates/brood-api/`, the folders, disks, and start preview endpoints of the API, and every command that starts or rebuilds a Workspace or clones a Git URL into a host folder | 🟢 |
| [API-host-folders-listed-by-name](API-host-folders-listed-by-name.md) | The API lists the names of the host's folders, so that a UI can offer them for a start | `crates/brood-api/`, the folders endpoint of the API, and the start form of the web UI | 🟢 |
| [API-host-requirements-checked-not-enforced](API-host-requirements-checked-not-enforced.md) | Brood checks hostRequirements against the engine, names what falls short, and starts the Workspace all the same | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-run-args-named-or-refused](API-run-args-named-or-refused.md) | Brood applies a named list of run arguments, names those it reads and leaves out, and refuses the rest | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-server-relay-and-listen-ports](API-server-relay-and-listen-ports.md) | The Brood Server runs as long as its Workspace, a relay says whether it answers, one byte on its socket stops it, and it listens on a port only for `Listen` | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/` | 🟢 |
| [API-sessions-resume-where-stopped](API-sessions-resume-where-stopped.md) | A Session resumes each client where its output stopped, and takes back the attach of a client that names itself | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood shell`, `brood exec`, `brood claude`, `brood sessions`, `brood attach`, and `brood kill`, and every UI | 🟢 |
| [API-settings-file-with-program-keys](API-settings-file-with-program-keys.md) | Brood keeps the user's settings in one JSON file on the host, under named keys kept apart by program, each of which holds without a new start of brood serve | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood serve`, the file `brood/settings.json` in the host user's configuration, the settings dialog of the web UI | 🟢 |
| [API-ui-through-local-http-api](API-ui-through-local-http-api.md) | Every UI drives Brood through a local HTTP and WebSocket API, the web UI being one client of it | every UI of Brood, the command `brood serve`, and the crate that serves the API | 🟢 |
| [API-uploads-written-into-workspace](API-uploads-written-into-workspace.md) | The API writes a file the user hands over into a folder of its own in the Workspace | `crates/brood-api/`, the uploads endpoint of the API, and the Claude chat of the web UI | 🟢 |
| [API-volumes-networks-watched-read-only](API-volumes-networks-watched-read-only.md) | The UI shows the volumes and networks of the engine, with what uses them, and changes none of them | `crates/brood-core/`, `crates/brood-api/`, the volumes and networks endpoints of the API, and the web UI | 🟢 |
| [API-vscode-runs-with-guessed-uri](API-vscode-runs-with-guessed-uri.md) | Brood runs a Workspace's VS Code tasks and launch configurations without a debugger, from a subset it reads with VS Code's aliases | `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood task` and `brood launch`, the web UI | 🟢 |
| [API-workspace-rebuilt-from-its-definition](API-workspace-rebuilt-from-its-definition.md) | Brood rebuilds a Workspace from its Definition, and takes the old container away only once the new one can be created | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood rebuild`, the Workspace endpoints of the API, the Workspace's menu in the web UI | 🟢 |
| [API-workspace-stop-keeps-container](API-workspace-stop-keeps-container.md) | Brood stops a Workspace and keeps its container, from the CLI, the API, and the web UI | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the Workspace endpoints of the API, and the web UI | 🟢 |
| [API-workspace-usage](API-workspace-usage.md) | Brood reports what a Workspace uses from the engine, its peaks from the container's cgroup, and its own processes from /proc | `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, the command `brood stats`, the usage endpoints of the API, and the web UI | 🟢 |
| [ARC-backends-open-to-new-operations](ARC-backends-open-to-new-operations.md) | Container platforms sit behind one Backend trait that creates, starts, and removes containers, and grows by the ADRs that need an operation | `crates/brood-core/` | 🟢 |
| [ARC-crates-with-local-api](ARC-crates-with-local-api.md) | Seven crates with a fixed dependency graph, the local API a crate of its own | `crates/`, `Cargo.toml` | 🟢 |
| [ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md) | A helper container with ORAS fetches a Feature into a volume, and a committed container installs it into a cached image | `crates/brood-core/`, `crates/brood-devcontainer/`, every command that starts a Workspace from a definition with Features | 🟢 |
| [ARC-git-urls-cloned-by-helper](ARC-git-urls-cloned-by-helper.md) | A short-lived container with git clones a Git URL, and a volume clone mounts only its subfolder | `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-cli/`, every command that starts a Workspace from a Git URL | 🟢 |
| [ARC-host-ids-for-remote-user](ARC-host-ids-for-remote-user.md) | The remote user gets the host user's IDs under rootful engines and rootless Podman | `crates/brood-core/`, every command that creates a Workspace from a host folder | 🟢 |
| [ARC-images-built-from-dockerfile](ARC-images-built-from-dockerfile.md) | Brood builds a definition's Dockerfile through the engine's API, tagged by a hash of its inputs | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [ARC-record-labels-in-one-module](ARC-record-labels-in-one-module.md) | The engine's labels are the only record of the Workspaces, one module of brood-core writes and reads them, and one file names the current one | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, every command that finds or lists a Workspace, every change that writes or reads a label Brood writes | 🟢 |
| [ARC-start-removal-steps-shared](ARC-start-removal-steps-shared.md) | The steps of a start and of a removal stand once, for the CLI and the API alike | `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, every command that starts, rebuilds, stops, or removes a Workspace or removes its data of Claude Code | 🟢 |
| [ARC-web-ui-controls-from-facet](ARC-web-ui-controls-from-facet.md) | The controls of the web UI come from facet, hivevm's design system, in its design Compact | `crates/brood-api/web/`, `crates/brood-api/build.rs`, every control of the web UI | 🟢 |
| [ARC-workspace-paths-and-clone-targets](ARC-workspace-paths-and-clone-targets.md) | Each Workspace lies at /workspaces/<name>, a second checkout at <repo>--<ticket>, a clone in dc-projects or a host folder the user names | `crates/brood-core/`, every command that creates a Workspace | 🟢 |
| [OPS-agents-work-tickets-in-parallel](OPS-agents-work-tickets-in-parallel.md) | Claude Code works tickets in parallel under a cap of two | every change, and every session that works a ticket under `docs/plan/` | 🟢 |
| [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) | Each Workspace shares the host's Claude Code folder as its base, keeps the data of each use in a folder of its own, and reads the user's settings read-only | `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, the web UI's settings of Claude Code and its dialog to remove a Workspace, the setting `claude.dataFolder`, the folder it names, the volume of a Workspace without the login, and the host's Claude Code folder | 🟢 |
| [OPS-engine-checks-gate-each-engine](OPS-engine-checks-gate-each-engine.md) | The engine tests decide in CI, one required check per engine of Q-4 | `.devcontainer/`, `.github/workflows/`, `nuc.toml`, `scripts/check-integration.sh`, the required checks named in `CONTRIBUTING.md`, every change that reaches the container engine | 🟢 |
| [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md) | brood serve and its Workspaces send to one collector, which the settings move while serve runs, and the UI shows whether each signal arrives | `crates/brood-api/`, `crates/brood-core/`, `crates/brood-cli/`, the command `brood serve`, the brood daemon, the settings `telemetry.*` and `claude.telemetry*`, the telemetry endpoint of the API, the section *Telemetry* of the settings in the web UI, every command that creates a Workspace | 🟢 |
| [OPS-programs-current-from-host-copies](OPS-programs-current-from-host-copies.md) | Brood brings Claude Code and gh into a Workspace from verified copies on the host, apart from their logins, and brings an older Claude Code up to its copy | `crates/brood-core/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, `brood up`, `brood rebuild`, `brood claude`, the start of a Workspace through the API, the Claude Code endpoints of the API, the start form and the chat of the web UI, and the folders `brood/claude` and `brood/gh` in the host user's cache | 🟢 |
| [OPS-release-is-one-static-archive](OPS-release-is-one-static-archive.md) | A release is one static archive of `brood` with both Brood Servers embedded | `.github/workflows/release.yml`, `scripts/build-release.sh`, `scripts/build-server.sh`, `.cargo/config.toml`, `crates/brood-server/`, `crates/brood-core/`, `crates/brood-cli/`, the tags `version/*` and the GitHub Releases of this repository | 🟢 |
| [OPS-rust-workspace-checks-declared](OPS-rust-workspace-checks-declared.md) | One Cargo workspace on a pinned stable Rust, its format, lint, build, and test each a check of `nuc.toml`, its protocol compiled without protoc | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `crates/`, `nuc.toml`, `.github/workflows/checks.yml`, the steps of `.github/workflows/release.yml` that check the workspace before the build | 🟢 |
| [SEC-actions-pinned-checked-by-adapter](SEC-actions-pinned-checked-by-adapter.md) | Workflows reference actions by major tag, the release workflow by commit SHA, checked by a script of the GitHub adapter | `.github/workflows/`, `.github/dependabot.yml`, `.github/scripts/check-action-refs.sh`, `.github/scripts/test-check-action-refs.sh`, the table of that check in `nuc.toml` | 🟢 |
| [SEC-engine-socket-kept-out](SEC-engine-socket-kept-out.md) | No Workspace gets the container engine's socket, whose mount Brood leaves out and names | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, `crates/brood-devcontainer/`, every command that creates a Workspace | 🟢 |
| [SEC-git-config-in-a-volume](SEC-git-config-in-a-volume.md) | Each new Workspace gets a git configuration, chosen at its start among the host's and git profiles, written by Brood into a volume of its own and mounted read-only, with `gh` as git's credential helper for GitHub | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood/git` in the host user's configuration, the volume `brood-git-<name>` of a Workspace, the keys `git.*` of `brood/settings.json`, every command that creates, starts, rebuilds, or removes a Workspace | 🟢 |
| [SEC-home-via-workspace-and-logins](SEC-home-via-workspace-and-logins.md) | A Definition reaches the host user's home only through the Workspace folder and the logins, and each host path reads as the kernel resolves it | `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, `brood up`, `brood rebuild`, the start and the rebuild of a Workspace through the API, the start preview of the API, the clone of a Git URL into a host folder, and the host's `curl` that loads the copies of Claude Code and `gh` | 🟢 |
| [SEC-host-access-asked-each-start](SEC-host-access-asked-each-start.md) | Each start of a Git URL's Workspace reaches the host only where the user allows it, also one by the folder of its clone | `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, every command that creates a Workspace from a Git URL or starts it again | 🟢 |
| [SEC-host-display-only-where-asked](SEC-host-display-only-where-asked.md) | A Workspace shows its windows on the host's display only where it is asked to | `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood up`, the web UI's start | 🟢 |
| [SEC-host-ports-allowed-per-start](SEC-host-ports-allowed-per-start.md) | A Workspace reaches a port of the host's loopback that its Definition or the user names, a Git URL's as its start allows by the CLI or the web UI, and never the container engine's | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-core/`, `crates/brood-cli/`, the commands `brood up` and `brood forward`, the start endpoints of the API, the start form and the button *Start* of the web UI | 🟢 |
| [SEC-lifecycle-and-host-commands](SEC-lifecycle-and-host-commands.md) | Lifecycle commands run in the Workspace through the Brood Server, the host command only for a local folder or on request | `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, every command that starts a Workspace | 🟢 |
| [SEC-logins-host-or-none-chosen](SEC-logins-host-or-none-chosen.md) | Each program's login in a new Workspace is the host's or none, chosen by the call, the settings, a GitHub remote, or a trusted source | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, `crates/brood-server/`, `crates/brood-client/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code | 🟢 |
| [SEC-selinux-off-and-no-relabel](SEC-selinux-off-and-no-relabel.md) | A container that mounts a host path runs without SELinux separation where the engine enforces SELinux, and Brood relabels nothing | `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-api/`, every command that creates or starts a Workspace or clones a Git URL into a host folder | 🟢 |
| [SEC-servers-placed-and-pruned](SEC-servers-placed-and-pruned.md) | Brood places the Brood Server itself, at a path that names its version and digest, and removes the old ones as root | `crates/brood-core/`, `crates/brood-server/`, the Definition of every Workspace Brood starts, every command that places or starts a Brood Server | 🟢 |
| [SEC-url-sources-read-within-clone](SEC-url-sources-read-within-clone.md) | Brood reads a source from a Git URL only within its clone, and follows no symbolic link there | `crates/brood-core/`, every command that starts a Workspace from a Git URL | 🟢 |

### Superseded and rejected

The record of what was decided against or replaced: read one when a change touches what it
governed, to learn why the current decision stands. A row moves here in the change that
flips its status.

| ADR | Title | Applies to | Status |
|-----|-------|------------|--------|
| [API-daemon-exposes-app-ports](API-daemon-exposes-app-ports.md) | The brood daemon holds every port between host and Workspace, and exposes an `appPort` on the host address it names | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood daemon`, `brood up`, `brood forward`, and `brood serve`, the web UI | ⚪ |
| [API-vscode-runs-with-aliases](API-vscode-runs-with-aliases.md) | Brood runs a Workspace's VS Code tasks and launch configurations without a debugger, from a subset it reads with VS Code's aliases | `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood task` and `brood launch`, the web UI | ⚪ |
| [OPS-rust-workspace-checked-by-nuc](OPS-rust-workspace-checked-by-nuc.md) | One Cargo workspace on a pinned stable Rust, checked by cargo, clippy, and rustfmt through `nuc gate`, its protocol compiled without protoc | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `crates/`, `scripts/check-build.sh`, `nuc.toml`, `.github/workflows/checks.yml` | ⚪ |
