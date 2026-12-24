# API-definition-subset-grown-by-adrs: Brood interprets devcontainer.json itself, its subset grown by each accepted ADR and by Features, and refuses the rest

- **Status:** 🟢 accepted
- **Date:** 2026-12-24
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace
- **Supersedes:** [API-subset-grown-by-accepted-adrs](API-subset-grown-by-accepted-adrs.md)

## Context

[API-subset-grown-by-accepted-adrs](API-subset-grown-by-accepted-adrs.md), accepted on
2026-12-07, has Brood interpret a named subset of `devcontainer.json` and refuse the rest. Its
clause 11 refuses a Feature's bind of a host path, and lets volume mounts pass. A volume whose
source is an absolute path mounts a host folder as a bind does, so it passed. A Feature's mounts
are merged after the home's rule judged the Definition, so no rule of the home, the engine's
socket, or host access judged it. Release 0.9.1 refuses each mount of a Feature from the host. The
maintainer approved that fix, and pull request #121 merged it on 2026-12-23.

This ADR states the decision whole, as the code does it now. Every clause keeps its number.
Clause 11 refuses each mount of a host path, and lets named volumes pass. Nothing else of the
decision changes. What follows is the context of the old ADR.

A Workspace is a Dev Container whose definition is a `devcontainer.json` (G-3). The Dev Container
specification defines that file. Its reference implementation is the `devcontainer` CLI of the Dev
Containers project, a Node.js program. VS Code and Codespaces each carry their own
implementation.

A host needs neither Node.js nor another implementation of the specification (*Constraints* of
the specification). Brood speaks the Docker API through its Backend
([ARC-backends-open-to-new-operations](ARC-backends-open-to-new-operations.md)). Pulling an image
and creating a container with mounts, a user, and environment variables are calls of that API.

The specification is large: Features, Dockerfiles, Compose, lifecycle commands, port forwarding,
and run arguments. Brood interprets the subset its Workspaces need. It accepts by name the few
properties an ADR lists as not acted on, and refuses every other one (G-11, *Non-Goals*). This
ADR holds the whole list of that subset. Where another ADR decides how Brood acts on a property,
the list links it.

A NUC project names Features, such as the GitHub CLI
(`ghcr.io/devcontainers/features/github-cli:1`). A Feature is an OCI artifact: a tarball with
`devcontainer-feature.json` and `install.sh`. Its `install.sh` runs as root during an image build,
with each option as an upper-cased variable. Its `devcontainer-feature.json` may itself ask for
more of the container: `containerEnv`, `mounts`, `privileged`, `capAdd`, `securityOpt`, `init`,
`entrypoint`, lifecycle commands, and `dependsOn`. A Feature that asks for one of these and does
not get it behaves unlike the same Feature in VS Code.

`devcontainer-lock.json`, beside the definition, pins each Feature to a digest in `resolved`.
[ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md) decides how a Feature
is fetched and built.

A Workspace that starts while silently ignoring part of its definition behaves unlike the same
definition in VS Code. Its user finds out only when something is missing (G-11).

Other accepted ADRs decide how Brood acts on a property they add: `runArgs`, `build`, the
lifecycle commands, the forwarded ports, `appPort`, and `hostRequirements`. Each is reviewed and
accepted on its own. Brood reads `customizations.brood` and refuses any other key under it, so
that a mistyped key is named like every other property.

## Decision

We will interpret a named subset of `devcontainer.json` in Brood's own crate, Features from an
OCI registry included, and refuse every other property.

1. **Own reading.** The crate `brood-devcontainer` must find, parse, and resolve a definition.
   `brood-core` must start the container from its result through the Backend. Brood must not
   call the `devcontainer` CLI or any other implementation of the specification.
2. **Finding.** A definition is `.devcontainer/devcontainer.json` in the source folder, otherwise
   `.devcontainer.json`. The file is JSON with comments and trailing commas.
3. **Subset.** Brood interprets these properties, and no other. The ADR named with each decides
   how Brood acts on it:
   - `name`, `image`, `workspaceFolder`, `workspaceMount`, `remoteUser`, `containerUser`,
     `containerEnv`, `remoteEnv`, and `mounts`, by this ADR;
   - `features`, by clauses 8 to 12, and `overrideFeatureInstallOrder`, by clause 13;
   - `${containerEnv:<name>}` in a value of `remoteEnv`, by
     [API-container-env-in-remote-env §1](API-container-env-in-remote-env.md);
   - the options `tmpfs-mode` and `tmpfs-size` of a tmpfs mount in `mounts`, by
     [API-run-args-named-or-refused §5](API-run-args-named-or-refused.md);
   - the options `z`, `Z`, `relabel=shared`, and `relabel=private` of a mount in its string form, by
     [SEC-selinux-off-and-no-relabel §8](SEC-selinux-off-and-no-relabel.md);
   - `build`, by [ARC-images-built-from-dockerfile §1](ARC-images-built-from-dockerfile.md);
   - `initializeCommand`, `onCreateCommand`, `postCreateCommand`, and `postStartCommand`, by
     [SEC-lifecycle-and-host-commands §1](SEC-lifecycle-and-host-commands.md);
   - `forwardPorts`, `portsAttributes`, and `otherPortsAttributes`, by
     [API-forwards-held-by-one-daemon §1](API-forwards-held-by-one-daemon.md);
   - `appPort`, by [API-forwards-held-by-one-daemon §13](API-forwards-held-by-one-daemon.md);
   - `runArgs`, by
     [API-run-args-named-or-refused §1](API-run-args-named-or-refused.md), its limits of
     memory and CPUs by
     [API-run-args-named-or-refused §6](API-run-args-named-or-refused.md);
   - `hostRequirements`, by
     [API-host-requirements-checked-not-enforced §1](API-host-requirements-checked-not-enforced.md).
4. **Variables.** Brood must substitute `${localWorkspaceFolder}`,
   `${localWorkspaceFolderBasename}`, `${containerWorkspaceFolder}`, and `${localEnv:<name>}`,
   with an optional default after a colon. The default runs to the closing brace, colons
   included. Brood must refuse any other variable by name. The one exception is
   `${containerEnv:<name>}` in `remoteEnv`, which
   [API-container-env-in-remote-env §1](API-container-env-in-remote-env.md) allows. The
   reference implementation leaves an unknown variable as written.
5. **Refusal.** A definition that holds a property outside the subset must be refused before any
   call to the engine. The message must name each such property.
   `$schema` and `customizations` are no such property. They hold settings for editors and other
   tools, which the specification lets every other tool ignore. Brood must ignore them, except
   `customizations.brood`. Brood reads its keys `hostPorts` and `display`, as
   [SEC-host-ports-refuse-the-engine §3](SEC-host-ports-refuse-the-engine.md) and
   [SEC-host-display-for-workspace §1](SEC-host-display-for-workspace.md) decide. Any other key
   under it, or a value of another form, must be refused by name.
6. **Growth.** A property joins the subset in the change that interprets it and tests it. The
   list of clause 3 grows in an accepted ADR that names the property as joining clause 3 and
   decides how Brood acts on it. The change that accepts such an ADR adds the property to the
   list of clause 3, with a link. A key of `customizations.brood` grows the same way.
7. **Record.** The container must carry the label `devcontainer.metadata` with the resolved
   `remoteUser`, so that a command on a found container reads the user from it.
8. **Features.** `features` maps a reference to its options: an object of strings and booleans,
   or a string, which is the option `version`. Each option reaches `install.sh` as the variable
   the specification names, over the Feature's own defaults.
9. **References.** A reference must be an OCI reference, `<registry>/<path>` with a tag or a
   digest. A tag left out is `latest`. A local Feature such as `./local-feature`, or a tarball
   URL, must be refused by name before any call to the engine.
10. **Lock.** Where `devcontainer-lock.json` lies beside the definition and holds a reference,
    lower-cased, Brood must install the digest of its `resolved`, whose repository must be the
    Feature's. Without an entry, the tag is resolved when the Workspace starts. Brood writes no
    lockfile.
11. **Feature metadata.** From a Feature's `devcontainer-feature.json`, Brood must interpret
    `options`, `containerEnv`, `mounts`, `dependsOn`, and `installsAfter`.
    - The derived image carries `containerEnv`.
    - The Workspace's container gets `mounts`, which may hold no variable.
    - Brood must refuse a Feature's mount of a host path. That is a bind, or a volume whose
      source is an absolute path.
    - Such a mount reaches the host from a file the user does not read, the engine's socket and
      the home included (Q-1). Brood merges a Feature's mounts after the home's rule judged the
      Definition.
    - Named volumes and tmpfs mounts pass.
    - Brood ignores descriptive properties and `customizations`.
    - Brood accepts `capAdd` and `securityOpt` and does not apply them. `brood up` names each as
      not applied.
    - Every other property must refuse the definition by the Feature's reference and the
      property's name, before the Workspace's container is created. Such properties are
      `privileged`, `init`, `entrypoint`, and the lifecycle commands.
12. **Dependencies.** A Feature that `dependsOn` names is installed with the options given there,
    whether or not the definition names it. The same digest with the same options is one
    Feature, however its reference is written.
13. **Order.** Brood installs in rounds.
    - A round holds each Feature whose `dependsOn` are installed, and whose `installsAfter` are
      installed or not present at all.
    - Where `overrideFeatureInstallOrder` names Features of a round, only those of the highest
      priority, the earliest in that list, install in it, and the rest wait. Otherwise the whole
      round installs by reference.
    - Brood must refuse a cycle, naming its Features.
    - `installsAfter` and `overrideFeatureInstallOrder` match a Feature by its repository,
      without tag or digest.

    `overrideFeatureInstallOrder` is in the subset of clause 3.
14. **Not acted on.** Brood must accept `shutdownAction`. Brood must name it as not acted on in
    the phase `not-applied` of each `brood up`. Brood stops no Workspace when a tool closes.
    `hostRequirements` is in the subset of clause 3. Of it, `storage` and `gpu` are named so, as
    [API-host-requirements-checked-not-enforced §2](API-host-requirements-checked-not-enforced.md)
    decides. Every other property outside the subset stays refused, such as `postAttachCommand`.

**Out of scope:**

- the Feature properties of clause 11 that Brood refuses, and applying `capAdd` and
  `securityOpt`;
- variables such as `${devcontainerId}` in a Feature's `mounts`;
- local Features, tarball URLs, and private registries;
- Compose;
- how Brood acts on a property of clause 3 that another ADR decides, which that ADR states;
- stopping and removing a Workspace, which the Backend does;
- acting on `shutdownAction`.

## Latitude

None.

## Alternatives considered

- **The official `devcontainer` CLI** — an earlier decision, rejected, chose to start every
  Workspace through `devcontainer up` and to read the container, the remote user, and the remote
  folder from its JSON result. It covers the whole specification, Features and Compose included.
  It did not stand: every host needs Node.js and the CLI, against the *Constraints*, and Brood
  would depend on the shape of the CLI's output.
- **A first subset without Features** — an earlier decision read the definition itself, with the
  nine properties of the first item of clause 3, and refused `features`. Its clauses live on
  here. It did not stand alone: a NUC project names Features, so its Definition was refused.
- **Growth only by a superseding ADR** — an earlier decision held the list of clause 3 closed to
  all but an ADR that superseded it. Six accepted ADRs grew it without that, and a supersession
  per property would copy every clause of this ADR each time.
- **Ignore every key of `customizations`** — the same earlier decision said so, though Brood read
  `customizations.brood` and refused any other key under it. A mistyped key under
  `customizations.brood`, such as `hostPort`, would leave a port or the display out without a word,
  unlike every other property.
- **Ignore unknown properties with a warning** — a Workspace would start without its Features or
  its forwarded ports, and its user would learn of it only by what fails later.
- **A full implementation from the start** — months of work before the first Workspace starts,
  and most of it for properties no user of Brood needs.
- **A list of clause 3 that names only this ADR's properties** — a reader would have to search
  every ADR to learn what Brood interprets.
- **Install several Features in the order the file names them** — the specification gives the
  object's order no meaning, so the same definition could install differently in VS Code.
- **Ignore a Feature property Brood does not act on** — a Feature asking for `privileged` or an
  `entrypoint` would start without it and fail later, as with unknown properties.
- **Apply `capAdd` and `securityOpt` as VS Code does** — the Rust Feature asks for `SYS_PTRACE`
  and `seccomp=unconfined`, which would weaken every Workspace with it. Rust builds without
  them; only a debugger needs them.
- **Refuse `capAdd` and `securityOpt`** — Brood could not start its own repository, whose Rust
  Feature asks for both.
- **Refuse `shutdownAction`** — Brood could not start its own repository, whose definition holds
  it, though it does not change what the Workspace holds.
- **Ignore `shutdownAction` without a word** — a user would not learn that Brood stops no
  Workspace when a tool closes.
- **Check `hostRequirements` against the host** — the engine's resources bound a container, not
  the host's; on macOS and Windows they are those of the engine's virtual machine.
  [API-host-requirements-checked-not-enforced §3](API-host-requirements-checked-not-enforced.md)
  checks what the engine offers instead.
- **Refuse a dependency the definition does not name** — a definition that starts in VS Code
  would fail in Brood.

## Sources / Prior art

- The Dev Container JSON reference: <https://containers.dev/implementors/json_reference/>.
- The Dev Container specification and its variables:
  <https://containers.dev/implementors/spec/>.
- Dev Container Features, their metadata and `install.sh`:
  <https://containers.dev/implementors/features/>.
- The distribution of Features through OCI registries:
  <https://containers.dev/implementors/features-distribution/>.
- The lockfile:
  <https://github.com/devcontainers/spec/blob/main/docs/specs/devcontainer-lockfile.md>.
- The GitHub CLI Feature, whose metadata holds options, `customizations`, and `installsAfter`:
  <https://github.com/devcontainers/features/tree/main/src/github-cli>.
- The `devcontainer` CLI, the reference implementation: <https://github.com/devcontainers/cli>.
- Its metadata label: <https://containers.dev/implementors/reference/#labels>.
- DevPod, which reads `devcontainer.json` in Go without Node.js:
  <https://github.com/loft-sh/devpod>.
- [API-subset-grown-by-accepted-adrs](API-subset-grown-by-accepted-adrs.md), whose clauses this
  ADR restates.
- The code read on 2026-12-24, at release 0.9.1: `parse_metadata` in
  `crates/brood-devcontainer/src/feature.rs` and `Mount::host_path` in
  `crates/brood-devcontainer/src/mount.rs`, with the commit that refuses a Feature's volume whose
  source is a host path.

## Consequences

- Positive: `brood` is one binary plus its Brood Server; a host needs only a container engine.
- Positive: a definition with Features from a registry starts without Node.js on the host.
- Positive: every property Brood starts with is one it tests, Feature metadata included.
- Positive: clause 3 names every property Brood interprets, and where its behaviour is decided.
- Negative: a definition with Compose is refused until the subset grows.
- Negative: a Feature that asks for `privileged`, `init`, or an `entrypoint` is refused, though
  VS Code would start it. One that asks for `capAdd` or `securityOpt` starts without them.
- Negative: where Brood's reading and the reference implementation differ, the same definition
  starts differently in VS Code and in Brood.
- Negative: each ADR that adds a property to the subset has to be linked in clause 3.
- Follow-ups: the Feature properties Brood refuses, where a project's Features need them.

## Enforcement

The unit tests of `brood-devcontainer`, in `tests/definition.rs` and `tests/features.rs`, parse JSON
with comments. They resolve each property and variable of clauses 3 and 4, and refuse an unknown
property by name. They parse a Feature's reference, its options, and the lockfile's digest, and
order Features by clause 13. They refuse by name a local Feature, a cycle, and a Feature property of
clause 11. They refuse a Feature's bind of a host path. They refuse its volume whose source is an
absolute path in the string form and the object form (clause 11). They accept `shutdownAction` of
clause 14 and still refuse `postAttachCommand`. The tests of `brood-core` start a Workspace from a
resolved definition with the fake Backend, in `src/workspace.rs`, `src/features.rs`, and
`src/place.rs`. In CI, the integration test `crates/brood-cli/tests/workspaces.rs` starts a
Workspace with the GitHub CLI Feature, and one with the Rust Feature and an option. It starts this
repository's own definition and names `shutdownAction` as not acted on (clause 14). Each cites this
ADR with a `Verifies:` marker. The structural test of the crate graph keeps the engine out of the
crate. The unit test `customizations_brood_reads_host_ports_and_display_and_refuses_another_key` in
`crates/brood-devcontainer/src/brood.rs` reads both keys of `customizations.brood` and refuses
another key and a value of another form (clause 5). Each property of clause 3 that another ADR
decides is verified by the tests that ADR names.
