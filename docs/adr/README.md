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
  `# <CAT>-<slug>: <title>`, the category from the [list](#categories). The author picks the
  identifier when creating the file, and it never changes or returns
  ([NUC-adrs-are-named-by-category §1](NUC-adrs-are-named-by-category.md)).
- **Wording.** The *Decision* and the *Enforcement* follow the writing rule of
  [`AGENTS.md` §4](../../AGENTS.md#4-working-style).
- **Index.** The tables below list the project's ADRs, grouped by category, and no `NUC-` ADR
  ([NUC-adrs-are-named-by-category §5](NUC-adrs-are-named-by-category.md)). They change in the same
  commit as the ADR they describe, for additions, supersessions, and status flips alike. The status
  is shown via the legend's bullet and the ADR's `Applies to` header is mirrored verbatim in its own
  column. The index routes a reader from a change to the decisions that bind it, so a row says what
  its ADR governs without the file being opened. Two tables keep what a session reads apart from
  what it looks up: an accepted or proposed ADR sits under **Binding**, a superseded or rejected one
  under **Superseded and rejected**, and a status flip moves the row.
- **Identifiers are permanent once on `main`.** A normalization keeps them, and only a merged or
  split ADR takes a new one
  ([NUC-decisions-are-proposed-then-accepted §8](NUC-decisions-are-proposed-then-accepted.md)).
  Between two normalizations, never rename, delete, or merge an ADR there: other ADRs, commits
  (`Implements <CAT>-<slug>`), and code cite it. A superseded ADR keeps its file and its body. The
  superseding ADR's `Supersedes` field names it from the proposal on; its `Status` line flips to
  `⚪ superseded by <CAT>-<slug>` in the change where a human accepts the successor
  ([NUC-adrs-are-named-by-category §4](NUC-adrs-are-named-by-category.md)), its index row moving
  with it.
- **Between normalizations, sprawl is curbed by supersession, never by editing.** One ADR may
  supersede several whose decisions have grown into one. Its `Supersedes` field names each, and
  each flips its status when the superseding ADR is accepted, so the set an agent reads shrinks
  while every identifier and every body stays.
- **A normalization restates the record**
  ([NUC-decisions-are-proposed-then-accepted §8](NUC-decisions-are-proposed-then-accepted.md)).
  - **Start.** The tree has no proposed ADR, no feature spec or ticket under `docs/plan/`, and
    green checks.
  - **Steps.** Three, in this order on one branch, each handed to the human and confirmed
    before the next begins: the restated specification, whose `G-n` and `Q-n` run from 1; the
    supersessions it calls for; and the restated record. The record begins once the human has
    decided each supersession. One pull request lands them, merged by a human.
  - **Identifiers.** An ADR restated alone keeps its identifier; a merged or split one takes a
    new one. The `NUC-` files stay as the release brought them.
  - **Clauses.** Every clause of an old ADR lives on in one new ADR. The hand-off of the
    record lists each clause with the new ADR that carries it.
  - **Header.** A new ADR keeps the status of the ADRs it restates. Its `Deciders` name all of
    theirs, its `Date` is the latest of theirs, and it has no `Supersedes` field. In an
    adoption, an ADR the project had accepted stays accepted. A decision found outside any
    record enters as proposed.
  - **Dead ADRs.** Superseded and rejected ADRs are deleted. What one of them chose, and why it
    did not stand, becomes an entry under *Alternatives considered* in the new ADR that governs
    its topic.
  - **References.** Each step moves its references with a map, old to new, applied by the map
    script of the `normalize` skill. The map stands in the hand-off, and in the commit body under a
    line that reads `ADR map:` alone, and in no document. A commit older than the normalization
    cites the identifiers it had then.
- **Cite only what exists.** Every citation, `<CAT>-<slug>` or a clause `<CAT>-<slug> §n`, names a
  file already in this directory. An anticipated follow-up is described by topic ("a follow-up ADR
  on session storage"). What counts as a citation, and its form in Markdown, is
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
| [API-container-env-in-remote-env](API-container-env-in-remote-env.md) | Brood resolves `${containerEnv:...}` in `remoteEnv` from the container's own environment when its server starts | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that starts a process in a Workspace | 🟢 |
| [API-devcontainer-json-subset-with-features](API-devcontainer-json-subset-with-features.md) | Brood interprets devcontainer.json itself, its subset grown by Features from a registry, and refuses the rest | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-forwards-held-by-daemon](API-forwards-held-by-daemon.md) | The brood daemon alone holds the forwards of every Workspace, the ports it names and the ports it opens | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood daemon`, `brood up`, `brood forward`, and `brood serve` | 🟢 |
| [API-host-browser-opened-for-ports](API-host-browser-opened-for-ports.md) | Brood opens the host's browser where a port's attributes ask, reads appPort as a forwarded port, and links each forward in the web UI | `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-api/`, `crates/brood-client/src/forward.rs`, the web UI | 🟢 |
| [API-resource-limits-and-host-requirements](API-resource-limits-and-host-requirements.md) | Brood applies limits of memory and CPUs from runArgs, and checks the CPUs and memory of hostRequirements against the engine | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-run-args-from-named-list](API-run-args-from-named-list.md) | Brood applies the run arguments of a named list, and the options of a tmpfs mount | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [API-server-relay-and-stop-byte](API-server-relay-and-stop-byte.md) | The Brood Server runs as long as its Workspace, a relay says whether it answers, and one byte on its socket stops it | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/` | 🟢 |
| [API-sessions-resume-where-stopped](API-sessions-resume-where-stopped.md) | A Session resumes each client where its output stopped, and takes back the attach of a client that names itself | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood shell`, `brood exec`, `brood claude`, `brood sessions`, `brood attach`, and `brood kill`, and every UI | 🟢 |
| [API-ui-through-local-http-api](API-ui-through-local-http-api.md) | Every UI drives Brood through a local HTTP and WebSocket API, the web UI being one client of it | every UI of Brood, the command `brood serve`, and the crate that serves the API | 🟢 |
| [API-vscode-tasks-and-launch-run](API-vscode-tasks-and-launch-run.md) | Brood runs a Workspace's VS Code tasks and launch configurations without a debugger, from a subset it reads | `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood task` and `brood launch`, the web UI | 🟢 |
| [API-workspace-usage](API-workspace-usage.md) | Brood reports what a Workspace uses from the engine, its peaks from the container's cgroup, and its own processes from /proc | `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, the command `brood stats`, the usage endpoints of the API, and the web UI | 🟢 |
| [ARC-backends-start-containers](ARC-backends-start-containers.md) | Container platforms sit behind one Backend trait that also pulls, creates, and starts containers | `crates/brood-core/` | 🟢 |
| [ARC-crates-with-local-api](ARC-crates-with-local-api.md) | Seven crates with a fixed dependency graph, the local API a crate of its own | `crates/`, `Cargo.toml` | 🟢 |
| [ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md) | A helper container with ORAS fetches a Feature into a volume, and a committed container installs it into a cached image | `crates/brood-core/`, `crates/brood-devcontainer/`, every command that starts a Workspace from a definition with Features | 🟢 |
| [ARC-images-built-from-dockerfile](ARC-images-built-from-dockerfile.md) | Brood builds a definition's Dockerfile through the engine's API, tagged by a hash of its inputs | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | 🟢 |
| [ARC-git-urls-cloned-by-helper](ARC-git-urls-cloned-by-helper.md) | A short-lived container with git clones a Git URL, and a volume clone mounts only its subfolder | `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-cli/`, every command that starts a Workspace from a Git URL | 🟢 |
| [ARC-host-ids-gated-per-engine](ARC-host-ids-gated-per-engine.md) | The remote user takes the host user's IDs under a rootful engine and under rootless Podman, and a required check measures each engine | `crates/brood-core/`, the jobs `integration`, `podman`, and `kiri` of `.github/workflows/checks.yml`, every command that creates a Workspace from a host folder | 🟢 |
| [ARC-start-steps-in-one-place](ARC-start-steps-in-one-place.md) | The steps after a start live in one module of brood-api, which brood up and the API's start both call | `crates/brood-api/`, `crates/brood-cli/`, every command that starts a Workspace| 🟢 |
| [ARC-workspace-paths-and-clone-targets](ARC-workspace-paths-and-clone-targets.md) | Each Workspace lies at /workspaces/<name>, a second checkout at <repo>--<ticket>, a clone in dc-projects or a host folder the user names | `crates/brood-core/`, every command that creates a Workspace | 🟢 |
| [ARC-workspaces-recorded-as-container-labels](ARC-workspaces-recorded-as-container-labels.md) | The engine's container labels are the only record of the Workspaces, and one file names the current one | `crates/brood-core/`, `crates/brood-cli/`, every command that finds or lists a Workspace | 🟢 |
| [OPS-agents-work-tickets-in-parallel](OPS-agents-work-tickets-in-parallel.md) | Claude Code works tickets in parallel under a cap of two | every change, and every session that works a ticket under `docs/plan/` | 🟢 |
| [OPS-devcontainer-rust-without-engine](OPS-devcontainer-rust-without-engine.md) | The Dev Container adds Rust and no engine; tests that need one run in CI | `.devcontainer/`, `.github/workflows/checks.yml` | 🟢 |
| [OPS-engine-tests-in-ci-alone](OPS-engine-tests-in-ci-alone.md) | No one runs the engine tests before a push; the job integration decides them, at the cost of a round of CI | `scripts/check-integration.sh`, `.github/workflows/checks.yml`, every change that reaches the container engine| 🟢 |
| [OPS-protos-compiled-without-protoc](OPS-protos-compiled-without-protoc.md) | The protocol is compiled by protox in Rust, without a protoc binary | `crates/brood-proto/` | 🟢 |
| [OPS-rust-workspace-with-cargo](OPS-rust-workspace-with-cargo.md) | One Cargo workspace on a pinned stable Rust, checked by cargo, clippy, and rustfmt | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `crates/`, `scripts/check-build.sh`, `.github/workflows/checks.yml` | 🟢 |
| [OPS-serve-exports-telemetry-over-otlp](OPS-serve-exports-telemetry-over-otlp.md) | brood serve sends its own and its Workspaces' metrics, logs, and traces to a collector over OTLP/HTTP, and never fails for it | `crates/brood-api/`, `crates/brood-core/`, the command `brood serve` | 🟢 |
| [OPS-server-binaries-beside-brood](OPS-server-binaries-beside-brood.md) | brood finds the Brood Server binaries in a directory beside itself | `crates/brood-core/`, `crates/brood-cli/` | 🟢 |
| [OPS-releases-on-version-path-tags](OPS-releases-on-version-path-tags.md) | A release is cut by pushing a tag version/X.Y.Z on main, which a workflow builds into a static Linux archive with checksums and provenance | `.github/workflows/release.yml`, `scripts/build-release.sh`, the tags `version/*` and the GitHub Releases of this repository | 🟢 |
| [OPS-claude-installed-by-official-installer](OPS-claude-installed-by-official-installer.md) | brood up installs Claude Code natively with Anthropic's own installer, where a Workspace lacks it | `brood up`, the start of a Workspace through the API, `brood claude`, and the Claude Code endpoints of the API | 🟢 |
| [OPS-server-linked-static-musl](OPS-server-linked-static-musl.md) | The Brood Server is linked static for musl by rust-lld, without a C toolchain | `crates/brood-server/`, `.cargo/config.toml`, `scripts/build-server.sh` | 🟢 |
| [SEC-action-refs-sha-for-release](SEC-action-refs-sha-for-release.md) | Workflows reference actions by major tag, the release workflow by commit SHA | `.github/workflows/`, `.github/dependabot.yml`, `scripts/check-action-refs.sh` | 🟢 |
| [SEC-host-display-for-workspace](SEC-host-display-for-workspace.md) | A Workspace shows its windows on the host's display only where it is asked to | `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood up`, the web UI's start | 🟢 |
| [SEC-host-ports-reachable-from-workspace](SEC-host-ports-reachable-from-workspace.md) | A Workspace reaches a port of the host's loopback that its Definition or the user names, through its Exec Tunnel | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-core/`, the commands `brood up` and `brood forward` | 🟢 |
| [SEC-url-sources-read-within-clone](SEC-url-sources-read-within-clone.md) | Brood reads a source from a Git URL only within its clone, and follows no symbolic link there | `crates/brood-core/`, every command that starts a Workspace from a Git URL | 🟢 |
| [SEC-server-placed-by-digest](SEC-server-placed-by-digest.md) | Brood places the Brood Server itself, at a path that names its version and digest | `crates/brood-core/`, `crates/brood-server/`, the definition of every Workspace Brood starts | 🟢 |
| [SEC-logins-shared-with-local-sources](SEC-logins-shared-with-local-sources.md) | A local folder's Workspace shares the host's Claude Code and gh logins, a Git URL's only on request | `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, every command that creates a Workspace or starts Claude Code | 🟢 |
| [SEC-lifecycle-and-host-commands](SEC-lifecycle-and-host-commands.md) | Lifecycle commands run in the Workspace through the Brood Server, the host command only for a local folder or on request | `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, every command that starts a Workspace | 🟢 |
| [SEC-selinux-off-for-host-binds](SEC-selinux-off-for-host-binds.md) | A container that binds a host path runs without SELinux separation where the engine enforces SELinux | `crates/brood-core/`, `crates/brood-api/`, every command that creates a Workspace or clones a Git URL into a host folder | 🟢 |

### Superseded and rejected

The record of what was decided against or replaced: read one when a change touches what it
governed, to learn why the current decision stands. A row moves here in the change that
flips its status.

| ADR | Title | Applies to | Status |
|-----|-------|------------|--------|
| [ARC-host-ids-under-every-engine](ARC-host-ids-under-every-engine.md) | The remote user takes the host user's IDs under a rootful engine and under rootless Podman, which maps the host user by keep-id | `crates/brood-core/`, `.github/workflows/podman.yml`, every command that creates a Workspace from a host folder| ⚪ |
| [API-ports-found-and-forwarded](API-ports-found-and-forwarded.md) | Brood forwards the ports a Workspace names and the ports it opens, TCP and UDP, under their attributes | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood forward`, `brood serve`, and `brood daemon` | ⚪ |
| [API-sessions-with-watchers](API-sessions-with-watchers.md) | A Session has one client that writes and any number that watch, ends by its id, and survives a broken tunnel | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood shell`, `brood exec`, `brood claude`, `brood sessions`, `brood attach`, and `brood kill`, and every UI | ⚪ |
| [ARC-host-daemon-holds-forwards](ARC-host-daemon-holds-forwards.md) | A brood daemon on the host holds the forwards of every running Workspace, started on demand | `crates/brood-cli/`, `crates/brood-api/`, `crates/brood-client/`, the commands `brood daemon`, `brood up`, `brood forward`, and `brood serve` | ⚪ |
| [API-sessions-outlive-their-client](API-sessions-outlive-their-client.md) | Every terminal and process is a Session of the Brood Server, which one client at a time attaches to and detaches from | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood shell`, `brood exec`, `brood claude`, `brood sessions`, and `brood attach`, and every UI | ⚪ |
| [API-ports-forwarded-through-tunnel](API-ports-forwarded-through-tunnel.md) | A forwarded port is served on the host's loopback and carried through the Exec Tunnel by a call of its own | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood forward` and `brood serve` | ⚪ |
| [API-server-outlives-its-tunnel](API-server-outlives-its-tunnel.md) | The Brood Server runs as long as its Workspace, and each Exec Tunnel reaches it through a relay on a Unix socket | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/` | ⚪ |
| [OPS-releases-on-version-tags](OPS-releases-on-version-tags.md) | A release is cut by pushing a tag vX.Y.Z, which a workflow builds into a static Linux archive with checksums and provenance | `.github/workflows/release.yml`, `scripts/build-release.sh`, the tags `v*` and the GitHub Releases of this repository | ⚪ |
| [SEC-brood-places-its-server](SEC-brood-places-its-server.md) | Brood places the Brood Server into a Workspace itself, never through a Feature | `crates/brood-core/`, `crates/brood-server/`, the definition of every Workspace Brood starts | ⚪ |
| [API-grpc-over-exec-tunnel](API-grpc-over-exec-tunnel.md) | Client and Brood Server speak gRPC over the Exec Tunnel, opened by a Handshake | `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-core/` | ⚪ |
| [ARC-remote-user-takes-host-ids](ARC-remote-user-takes-host-ids.md) | The remote user of a Workspace bound from a host folder takes the host user's UID and GID in the derived image | `crates/brood-core/`, every command that creates a Workspace from a host folder| ⚪ |
| [API-brood-interprets-devcontainer-json](API-brood-interprets-devcontainer-json.md) | Brood interprets devcontainer.json itself, a named subset that grows, and refuses the rest | `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace | ⚪ |
| [API-devcontainer-cli-starts-workspaces](API-devcontainer-cli-starts-workspaces.md) | The official devcontainer CLI starts every Workspace | `crates/brood-core/`, every command that creates or starts a Workspace | 🔴 |
| [ARC-workspace-paths-per-checkout](ARC-workspace-paths-per-checkout.md) | Each Workspace lies at /workspaces/<name>, a second checkout of a repository at <repo>--<ticket> | `crates/brood-core/`, every command that creates a Workspace | ⚪ |
| [ARC-crates-with-devcontainer-model](ARC-crates-with-devcontainer-model.md) | Six crates with a fixed dependency graph, the definition model a leaf without engine | `crates/`, `Cargo.toml` | ⚪ |
| [SEC-actions-by-major-tag](SEC-actions-by-major-tag.md) | Workflows keep referencing actions by major version tag | `.github/workflows/`, `.github/dependabot.yml` | ⚪ |
| [ARC-crates-depend-toward-proto](ARC-crates-depend-toward-proto.md) | Five crates with a fixed dependency graph, the protocol at its root | `crates/`, `Cargo.toml` | ⚪ |
| [ARC-backends-behind-one-trait](ARC-backends-behind-one-trait.md) | Container platforms sit behind one Backend trait, the Docker API through bollard first | `crates/brood-core/` | ⚪ |
| [SEC-claude-config-shared-by-default](SEC-claude-config-shared-by-default.md) | Every Workspace shares the host's Claude Code and gh logins, never isolated | `crates/brood-core/`, `crates/brood-cli/`, every command that creates a Workspace or starts Claude Code | ⚪ |
| [OPS-releases-by-manual-workflow](OPS-releases-by-manual-workflow.md) | A release is cut by hand in a workflow, as a static Linux archive with checksums and provenance | `.github/workflows/release.yml`, `scripts/build-release.sh`, the tags `v*` and the GitHub Releases of this repository | ⚪ |
