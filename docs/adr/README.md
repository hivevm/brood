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
[`scripts/check-docs.sh`](../../scripts/check-docs.sh) names in its header which of them it
verifies.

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
  the order of work is the `normalize` skill. Its map script moves the references.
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
| [API-chat-holds-one-claude-open](API-chat-holds-one-claude-open.md) | The chat of the web UI holds one Claude Code open for its conversation, and switches Remote Control on in it | `crates/brood-client/`, `crates/brood-api/`, the Claude Code endpoint, the conversations, and the terminal endpoint of the API where it starts Claude Code, the Claude chat and the button *Remote* of the web UI | 🟡 |
| [API-claude-prompt-read-as-stream](API-claude-prompt-read-as-stream.md) | The API starts Claude Code with a prompt as a detached Session on request, and a client reads it as it comes | `crates/brood-client/`, `crates/brood-api/`, the Claude Code endpoint of the API, and the Claude chat of the web UI | 🟢 |
| [API-container-env-in-remote-env](API-container-env-in-remote-env.md) | Brood resolves `${containerEnv:...}` in `remoteEnv` from the container's own environment when its server starts | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that starts a process in a Workspace | 🟢 |
| [API-container-storage-measured-on-demand](API-container-storage-measured-on-demand.md) | The API measures the disk storage of one container on request, and the web UI repeats that while it shows the container | `crates/brood-core/`, `crates/brood-api/`, the storage endpoints of the API, and the web UI | 🟢 |
| [API-conversations-read-from-transcripts](API-conversations-read-from-transcripts.md) | The API lists a Workspace's conversations with Claude Code and passes their transcripts on, and one process at a time writes each | `crates/brood-api/`, `crates/brood-client/`, the Claude chat and the button *Remote* of the web UI, the terminal endpoint of the API where it starts Claude Code | 🟡 |
| [API-daemon-holds-ports-both-ways](API-daemon-holds-ports-both-ways.md) | The brood daemon holds every port between host and Workspace in both directions, `brood forward --host-port` alone beside it, and opens the host's browser where a port asks | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood daemon`, `brood up`, `brood forward`, and `brood serve`, the web UI | 🟢 |
| [API-engine-cpus-shown](API-engine-cpus-shown.md) | The API and the web UI show how many CPUs the engine offers its containers | `crates/brood-api/`, the engine endpoint of the API, and the web UI | 🟢 |
| [API-engine-disk-space-shown-live](API-engine-disk-space-shown-live.md) | The API and the web UI show the used and the free space of the disks that hold the engine's data | `crates/brood-core/`, `crates/brood-api/`, the disks endpoint of the API, and the web UI | 🟢 |
| [API-foreign-containers-started-stopped-removed](API-foreign-containers-started-stopped-removed.md) | The UI shows the containers Brood did not start, and starts, stops, and removes one of them after a confirmation | `crates/brood-core/`, `crates/brood-api/`, the containers endpoints of the API, and the web UI | 🟢 |
| [API-host-folders-listed-by-name](API-host-folders-listed-by-name.md) | The API lists the names of the host's folders, so that a UI can offer them for a start | `crates/brood-api/`, the folders endpoint of the API, and the start form of the web UI | 🟢 |
| [API-relabel-options-read-not-applied](API-relabel-options-read-not-applied.md) | Brood reads the relabel options `z`, `Z`, and `relabel` of a mount, applies none of them, and names each | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-run-args-and-host-requirements](API-run-args-and-host-requirements.md) | Brood applies the run arguments of a named list with limits of memory and CPUs, and the options of a tmpfs mount, and checks hostRequirements against the engine | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-security-opt-read-not-applied](API-security-opt-read-not-applied.md) | Brood reads the run argument `--security-opt`, applies none of its values, and names each | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-server-relay-and-listen-ports](API-server-relay-and-listen-ports.md) | The Brood Server runs as long as its Workspace, a relay says whether it answers, one byte on its socket stops it, and it listens on a port only for `Listen` | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/` | 🟢 |
| [API-sessions-resume-where-stopped](API-sessions-resume-where-stopped.md) | A Session resumes each client where its output stopped, and takes back the attach of a client that names itself | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood shell`, `brood exec`, `brood claude`, `brood sessions`, `brood attach`, and `brood kill`, and every UI | 🟢 |
| [API-settings-kept-in-one-file](API-settings-kept-in-one-file.md) | Brood keeps the user's settings in one JSON file on the host, which the CLI and the API read and write | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the file `brood/settings.json` in the host user's configuration, the settings dialog of the web UI | 🟢 |
| [API-settings-name-trusted-urls](API-settings-name-trusted-urls.md) | Brood keeps the user's settings in one JSON file on the host, and one of them names the Git URLs that get a login | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the file `brood/settings.json` in the host user's configuration, the settings dialog of the web UI | 🟡 |
| [API-subset-grown-by-accepted-adrs](API-subset-grown-by-accepted-adrs.md) | Brood interprets devcontainer.json itself, its subset grown by each accepted ADR and by Features, and refuses the rest | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-volumes-networks-watched-read-only](API-volumes-networks-watched-read-only.md) | The UI shows the volumes and networks of the engine, with what uses them, and changes none of them | `crates/brood-core/`, `crates/brood-api/`, the volumes and networks endpoints of the API, and the web UI | 🟢 |
| [API-tmpfs-flags-passed-on](API-tmpfs-flags-passed-on.md) | Brood passes the flags `rw`, `exec`, `suid`, `dev`, and their opposites of a `--tmpfs` run argument to the engine | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-ui-through-local-http-api](API-ui-through-local-http-api.md) | Every UI drives Brood through a local HTTP and WebSocket API, the web UI being one client of it | every UI of Brood, the command `brood serve`, and the crate that serves the API | 🟢 |
| [API-uploads-written-into-workspace](API-uploads-written-into-workspace.md) | The API writes a file the user hands over into a folder of its own in the Workspace | `crates/brood-api/`, the uploads endpoint of the API, and the Claude chat of the web UI | 🟢 |
| [API-vscode-runs-with-aliases](API-vscode-runs-with-aliases.md) | Brood runs a Workspace's VS Code tasks and launch configurations without a debugger, from a subset it reads with VS Code's aliases | `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood task` and `brood launch`, the web UI | 🟢 |
| [API-workspace-stop-keeps-container](API-workspace-stop-keeps-container.md) | Brood stops a Workspace and keeps its container, from the CLI, the API, and the web UI | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the Workspace endpoints of the API, and the web UI | 🟢 |
| [API-workspace-usage](API-workspace-usage.md) | Brood reports what a Workspace uses from the engine, its peaks from the container's cgroup, and its own processes from /proc | `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, the command `brood stats`, the usage endpoints of the API, and the web UI | 🟢 |
| [ARC-backends-open-to-new-operations](ARC-backends-open-to-new-operations.md) | Container platforms sit behind one Backend trait that creates, starts, and removes containers, and grows by the ADRs that need an operation | `crates/brood-core/` | 🟢 |
| [ARC-crates-with-local-api](ARC-crates-with-local-api.md) | Seven crates with a fixed dependency graph, the local API a crate of its own | `crates/`, `Cargo.toml` | 🟢 |
| [ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md) | A helper container with ORAS fetches a Feature into a volume, and a committed container installs it into a cached image | `crates/brood-core/`, `crates/brood-devcontainer/`, every command that starts a Workspace from a definition with Features | 🟢 |
| [ARC-git-urls-cloned-by-helper](ARC-git-urls-cloned-by-helper.md) | A short-lived container with git clones a Git URL, and a volume clone mounts only its subfolder | `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-cli/`, every command that starts a Workspace from a Git URL | 🟢 |
| [ARC-host-ids-gated-per-engine](ARC-host-ids-gated-per-engine.md) | The remote user takes the host user's IDs under a rootful engine and under rootless Podman, and a required check measures each engine | `crates/brood-core/`, the jobs `integration`, `podman`, and `kiri` of `.github/workflows/checks.yml`, every command that creates a Workspace from a host folder | 🟢 |
| [ARC-images-built-from-dockerfile](ARC-images-built-from-dockerfile.md) | Brood builds a definition's Dockerfile through the engine's API, tagged by a hash of its inputs | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [ARC-start-steps-in-one-place](ARC-start-steps-in-one-place.md) | The steps after a start live in one module of brood-api, which brood up and the API's start both call | `crates/brood-api/`, `crates/brood-cli/`, every command that starts a Workspace | 🟢 |
| [ARC-workspace-paths-and-clone-targets](ARC-workspace-paths-and-clone-targets.md) | Each Workspace lies at /workspaces/<name>, a second checkout at <repo>--<ticket>, a clone in dc-projects or a host folder the user names | `crates/brood-core/`, every command that creates a Workspace | 🟢 |
| [ARC-workspaces-recorded-as-container-labels](ARC-workspaces-recorded-as-container-labels.md) | The engine's container labels are the only record of the Workspaces, and one file names the current one | `crates/brood-core/`, `crates/brood-cli/`, every command that finds or lists a Workspace | 🟢 |
| [OPS-agents-work-tickets-in-parallel](OPS-agents-work-tickets-in-parallel.md) | Claude Code works tickets in parallel under a cap of two | every change, and every session that works a ticket under `docs/plan/` | 🟢 |
| [OPS-ci-run-per-engine](OPS-ci-run-per-engine.md) | CI runs the check runner once without an engine and once on each engine Brood is tested on, each run a required check of its own | `.github/workflows/`, `scripts/check-all.sh`, the required checks named in `CONTRIBUTING.md` | 🟢 |
| [OPS-claude-kept-on-host](OPS-claude-kept-on-host.md) | Brood loads Claude Code once on the host and installs each Workspace from that copy | `brood up`, the start of a Workspace through the API, `brood claude`, the Claude Code endpoints of the API, and the folder `brood/claude` in the host user's cache | 🟢 |
| [OPS-engine-tests-only-in-ci](OPS-engine-tests-only-in-ci.md) | The Dev Container adds Rust and no engine, and the CI check integration alone decides the engine tests | `.devcontainer/`, `.github/workflows/checks.yml`, `scripts/check-integration.sh`, every change that reaches the container engine | 🟢 |
| [OPS-protos-compiled-without-protoc](OPS-protos-compiled-without-protoc.md) | The protocol is compiled by protox in Rust, without a protoc binary | `crates/brood-proto/` | 🟢 |
| [OPS-releases-on-version-path-tags](OPS-releases-on-version-path-tags.md) | A release is cut by pushing a tag version/X.Y.Z on main, which a workflow builds into a static Linux archive with checksums and provenance | `.github/workflows/release.yml`, `scripts/build-release.sh`, the tags `version/*` and the GitHub Releases of this repository | 🟢 |
| [OPS-rust-workspace-with-cargo](OPS-rust-workspace-with-cargo.md) | One Cargo workspace on a pinned stable Rust, checked by cargo, clippy, and rustfmt | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `crates/`, `scripts/check-build.sh`, `.github/workflows/checks.yml` | 🟢 |
| [OPS-serve-exports-telemetry-over-otlp](OPS-serve-exports-telemetry-over-otlp.md) | brood serve sends its own and its Workspaces' metrics, logs, and traces to a collector over OTLP/HTTP, and never fails for it | `crates/brood-api/`, `crates/brood-core/`, the command `brood serve` | 🟢 |
| [OPS-server-built-static-beside-brood](OPS-server-built-static-beside-brood.md) | The Brood Server is linked static for musl without a C toolchain, and brood finds its binaries beside itself | `crates/brood-server/`, `.cargo/config.toml`, `scripts/build-server.sh`, `crates/brood-core/`, `crates/brood-cli/` | 🟢 |
| [SEC-engine-socket-left-out](SEC-engine-socket-left-out.md) | A Workspace gets the logins the user chose and never the engine's socket, whose mount Brood leaves out | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code | 🟢 |
| [SEC-host-display-for-workspace](SEC-host-display-for-workspace.md) | A Workspace shows its windows on the host's display only where it is asked to | `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood up`, the web UI's start | 🟢 |
| [SEC-host-ports-refuse-the-engine](SEC-host-ports-refuse-the-engine.md) | A Workspace reaches a port of the host's loopback that its Definition or the user names, through its Exec Tunnel, and never the container engine's | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-core/`, the commands `brood up` and `brood forward` | 🟢 |
| [SEC-lifecycle-and-host-commands](SEC-lifecycle-and-host-commands.md) | Lifecycle commands run in the Workspace through the Brood Server, the host command only for a local folder or on request | `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, every command that starts a Workspace | 🟢 |
| [SEC-logins-for-trusted-urls](SEC-logins-for-trusted-urls.md) | A Workspace gets the logins the user chose, for a Git URL at its start or by a list of trusted sources | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code | 🟡 |
| [SEC-old-servers-pruned-as-root](SEC-old-servers-pruned-as-root.md) | Brood removes the folders of old Brood Servers as root, past a grace and only where no process runs from them | `crates/brood-core/src/place.rs`, `crates/brood-server/`, every command that places or starts a Brood Server | 🟢 |
| [SEC-release-actions-pinned-by-sha](SEC-release-actions-pinned-by-sha.md) | Workflows reference actions by major tag, the release workflow by commit SHA, checked in the GitHub adapter | `.github/workflows/`, `.github/dependabot.yml`, the check of action references under `scripts/host/github/` | 🟢 |
| [SEC-selinux-off-for-host-paths](SEC-selinux-off-for-host-paths.md) | A container that mounts a host path, by a bind or a volume named by its path, runs without SELinux separation where the engine enforces SELinux | `crates/brood-core/`, `crates/brood-api/`, every command that creates a Workspace or clones a Git URL into a host folder | 🟢 |
| [SEC-server-placed-by-digest](SEC-server-placed-by-digest.md) | Brood places the Brood Server itself, at a path that names its version and digest | `crates/brood-core/`, `crates/brood-server/`, the definition of every Workspace Brood starts | 🟢 |
| [SEC-url-sources-read-within-clone](SEC-url-sources-read-within-clone.md) | Brood reads a source from a Git URL only within its clone, and follows no symbolic link there | `crates/brood-core/`, every command that starts a Workspace from a Git URL | 🟢 |

### Superseded and rejected

The record of what was decided against or replaced: read one when a change touches what it
governed, to learn why the current decision stands. A row moves here in the change that
flips its status.

| ADR | Title | Applies to | Status |
|-----|-------|------------|--------|
| [API-foreign-containers-watched-read-only](API-foreign-containers-watched-read-only.md) | The UI shows the containers Brood did not start, with their use and their logs, and changes none of them | `crates/brood-core/`, `crates/brood-api/`, the containers endpoints of the API, and the web UI | ⚪ |
| [OPS-claude-installed-by-official-installer](OPS-claude-installed-by-official-installer.md) | brood up installs Claude Code natively with Anthropic's own installer, where a Workspace lacks it | `brood up`, the start of a Workspace through the API, `brood claude`, and the Claude Code endpoints of the API | ⚪ |
| [SEC-action-refs-sha-for-release](SEC-action-refs-sha-for-release.md) | Workflows reference actions by major tag, the release workflow by commit SHA | `.github/workflows/`, `.github/dependabot.yml`, `scripts/check-action-refs.sh` | ⚪ |
| [SEC-logins-chosen-by-profile](SEC-logins-chosen-by-profile.md) | A Workspace gets the logins the user chose, the host's own, those of a profile Brood keeps, or none | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code | ⚪ |
| [SEC-logins-shared-with-local-sources](SEC-logins-shared-with-local-sources.md) | A local folder's Workspace shares the host's Claude Code and gh logins, a Git URL's only on request | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, every command that creates a Workspace or starts Claude Code | ⚪ |
