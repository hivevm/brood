# API-devcontainer-json-subset-with-features: Brood interprets devcontainer.json itself, its subset grown by Features from a registry, and refuses the rest

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace
- **Supersedes:** [API-brood-interprets-devcontainer-json](API-brood-interprets-devcontainer-json.md)

## Context

A Workspace is a Dev Container whose definition is a `devcontainer.json` (G-3). The Dev Container
specification defines that file. Its reference implementation is the `devcontainer` CLI of the Dev
Containers project, a Node.js program. VS Code and Codespaces each carry their own
implementation.

The maintainer wants a host to need neither Node.js nor another implementation of the
specification (*Constraints*). Brood already speaks the Docker API through its Backend
([ARC-backends-start-containers](ARC-backends-start-containers.md)). Pulling an image and creating
a container with mounts, a user, and environment variables are calls of that API.

[API-brood-interprets-devcontainer-json](API-brood-interprets-devcontainer-json.md) decided the
own reading with a first subset. Its clause 6 lets the subset grow by an ADR that supersedes it.
This one carries its clauses over and adds `features`.

A NUC project names Features, such as the GitHub CLI
(`ghcr.io/devcontainers/features/github-cli:1`). A Feature is an OCI artifact: a tarball with
`devcontainer-feature.json` and `install.sh`. Its `install.sh` runs as root during an image build,
with each option as an upper-cased variable. Its `devcontainer-feature.json` may itself ask for
more of the container: `containerEnv`, `mounts`, `privileged`, `capAdd`, `securityOpt`, `init`,
`entrypoint`, lifecycle commands, and `dependsOn`. A Feature that asks for one of these and does
not get it behaves unlike the same Feature in VS Code.

`devcontainer-lock.json`, beside the definition, pins each Feature to a digest in `resolved`.
How a Feature is fetched and built is decided by
[ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md).

A Workspace that starts while silently ignoring part of its definition behaves unlike the same
definition in VS Code. Its user finds out only when something is missing (G-13).

## Decision

We will interpret a named subset of `devcontainer.json` in Brood's own crate, Features from an
OCI registry included, and refuse every other property.

1. **Own reading.** The crate `brood-devcontainer` must find, parse, and resolve a definition.
   `brood-core` must start the container from its result through the Backend. Brood must not
   call the `devcontainer` CLI or any other implementation of the specification.
2. **Finding.** A definition is `.devcontainer/devcontainer.json` in the source folder, otherwise
   `.devcontainer.json`. The file is JSON with comments and trailing commas.
3. **Subset.** The subset is `name`, `image`, `workspaceFolder`, `workspaceMount`, `remoteUser`,
   `containerUser`, `containerEnv`, `remoteEnv`, `mounts`, `features`, and
   `overrideFeatureInstallOrder`. The lifecycle commands join it by
   [SEC-lifecycle-and-host-commands](SEC-lifecycle-and-host-commands.md).
4. **Variables.** Brood must substitute `${localWorkspaceFolder}`,
   `${localWorkspaceFolderBasename}`, `${containerWorkspaceFolder}`, and `${localEnv:<name>}`,
   with an optional default after a colon. The default runs to the closing brace, colons
   included. Brood must refuse any other variable by name, such as `${containerEnv:PATH}`. The
   reference implementation leaves such a variable as written.
5. **Refusal.** A definition that holds a property outside the subset must be refused before any
   call to the engine. The message must name each such property.
   `$schema` and `customizations` are no such property. They hold settings for editors and other
   tools, which the specification lets every other tool ignore. Brood must ignore them.
6. **Growth.** A property joins the subset in the change that interprets it and tests it. The
   list of clause 3 grows in an ADR that supersedes this one, or in this one while it is
   proposed.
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
    `options`, `containerEnv`, `mounts`, `dependsOn`, and `installsAfter`. The derived image
    carries `containerEnv`. The Workspace's container gets `mounts`, which may hold no variable.
    A Feature's bind of a host path must be refused. It reaches the host from a file the user
    does not read, the engine's socket included (Q-1). Volume and tmpfs mounts pass.
    Descriptive properties and `customizations` are ignored. `capAdd` and `securityOpt` are
    accepted and not applied. `brood up` names each as not applied. Every other property
    must refuse the definition by the Feature's reference and the property's name, before the
    Workspace's container is created. Such properties are `privileged`, `init`, `entrypoint`, and
    the lifecycle commands.
12. **Dependencies.** A Feature that `dependsOn` names is installed with the options given there,
    whether or not the definition names it. The same digest with the same options is one
    Feature, however its reference is written.
13. **Order.** Brood installs in rounds. A round holds each Feature whose `dependsOn` are
    installed, and whose `installsAfter` are installed or not present at all. Where
    `overrideFeatureInstallOrder` names Features of a round, only those of the highest priority,
    the earliest in that list, install in it, and the rest wait. Otherwise the whole round
    installs by reference. A cycle must be refused, naming its Features. `installsAfter`
    and `overrideFeatureInstallOrder` match a Feature by its repository, without tag or digest.
    `overrideFeatureInstallOrder` joins the subset of clause 3.
14. **Not acted on.** `shutdownAction` and `hostRequirements` must be accepted, and Brood must
    name each as not acted on in the phase `not-applied` of each `brood up`. Brood stops no
    Workspace when a tool closes, and checks no host for its resources. Every other property
    outside the subset stays refused, such as `postAttachCommand`.

**Out of scope:**

- the Feature properties of clause 11 that Brood refuses, and applying `capAdd` and
  `securityOpt`;
- variables such as `${devcontainerId}` in a Feature's `mounts`;
- local Features, tarball URLs, and private registries;
- image builds from a Dockerfile, Compose, lifecycle commands, and port forwarding;
- stopping and removing a Workspace, which the Backend does;
- acting on `shutdownAction` and `hostRequirements`.

## Latitude

None.

## Alternatives considered

- **The official `devcontainer` CLI**, decided first by API-devcontainer-cli-starts-workspaces —
  it covers the whole specification, but every host needs Node.js and the CLI, and Brood depends
  on the shape of its output.
- **Ignore unknown properties with a warning** — a Workspace would start without its Features or
  its forwarded ports, and its user would learn of it only by what fails later.
- **A full implementation from the start** — months of work before the first Workspace starts,
  and most of it for properties no first user needs.
- **Install several Features in the order the file names them** — the specification gives the
  object's order no meaning, so the same definition could install differently in VS Code.
- **Ignore a Feature property Brood does not act on** — a Feature asking for `privileged` or an
  `entrypoint` would start without it and fail later, as the second alternative.
- **Apply `capAdd` and `securityOpt` as VS Code does** — the Rust Feature asks for `SYS_PTRACE`
  and `seccomp=unconfined`, which would weaken every Workspace with it. Rust builds without
  them; only a debugger needs them.
- **Refuse `capAdd` and `securityOpt`** — Brood could not start its own repository, whose Rust
  Feature asks for both.
- **Refuse `shutdownAction` and `hostRequirements`** — Brood could not start its own repository,
  whose definition holds both, though neither changes what the Workspace holds.
- **Ignore `shutdownAction` and `hostRequirements` without a word** — a user who set a host
  requirement would not learn that Brood checked none.
- **Check `hostRequirements` against the host** — the engine's resources bound a container, not
  the host's; on macOS and Windows they are those of the engine's virtual machine.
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
- DevPod, which reads `devcontainer.json` in Go without Node.js:
  <https://github.com/loft-sh/devpod>.

## Consequences

- Positive: a definition with Features from a registry starts without Node.js on the host.
- Positive: every property Brood starts with is one it tests, Feature metadata included.
- Negative: a definition with a Dockerfile or Compose is refused until the subset grows.
- Negative: a Feature that asks for `privileged`, `init`, or an `entrypoint` is refused, though
  VS Code would start it. One that asks for `capAdd` or `securityOpt` starts without them.
- Negative: where Brood's reading and the reference implementation differ, the same definition
  starts differently in VS Code and in Brood.
- Follow-ups: the Feature properties Brood refuses, where a project's Features need them.

## Enforcement

The unit tests of `brood-devcontainer` parse JSON with comments, resolve each property and
variable of clauses 3 and 4, and refuse an unknown property by name. They parse a Feature's
reference, its options, and the lockfile's digest, and order Features by clause 13. They refuse
by name a local Feature, a cycle, and a Feature property of clause 11. They accept the properties
of clause 14 and still refuse `postAttachCommand`. They cite this ADR with a `Verifies:` marker.
In the job `integration`, one test starts a Workspace with the GitHub CLI Feature, and one with
the Rust Feature and an option. One starts this repository's own definition and names
`shutdownAction` and `hostRequirements` as not acted on (clause 14). The structural test of the
crate graph keeps the engine out of the crate.
