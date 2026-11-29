# API-devcontainer-json-subset-with-features: Brood interprets devcontainer.json itself, its subset grown by one Feature from a registry, and refuses the rest

- **Status:** 🟡 proposed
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

We will interpret a named subset of `devcontainer.json` in Brood's own crate, one Feature from an
OCI registry included, and refuse every other property.

1. **Own reading.** The crate `brood-devcontainer` must find, parse, and resolve a definition.
   `brood-core` must start the container from its result through the Backend. Brood must not
   call the `devcontainer` CLI or any other implementation of the specification.
2. **Finding.** A definition is `.devcontainer/devcontainer.json` in the source folder, otherwise
   `.devcontainer.json`. The file is JSON with comments and trailing commas.
3. **Subset.** The subset is `name`, `image`, `workspaceFolder`, `workspaceMount`, `remoteUser`,
   `containerUser`, `containerEnv`, `remoteEnv`, `mounts`, and `features`.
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
8. **Features.** `features` maps a reference to its options. It may name one Feature, whose
   options are an empty object. A second Feature, or options, must be refused before any call to
   the engine, until the order and the options join the subset.
9. **References.** A reference must be an OCI reference, `<registry>/<path>` with a tag or a
   digest. A tag left out is `latest`. A local Feature such as `./local-feature`, or a tarball
   URL, must be refused by name before any call to the engine.
10. **Lock.** Where `devcontainer-lock.json` lies beside the definition and holds the reference,
    lower-cased, Brood must install the digest of its `resolved`. Without an entry, the tag is
    resolved when the Workspace starts. Brood writes no lockfile.
11. **Feature metadata.** From a Feature's `devcontainer-feature.json`, Brood must interpret
    `options`, whose defaults it passes to `install.sh`, and `containerEnv`, which the derived
    image carries. `installsAfter` names Features that need not be present and has no effect on
    one Feature. Descriptive properties and `customizations` are ignored. Every other property,
    such as `privileged`, `entrypoint`, `mounts`, or `dependsOn`, must refuse the definition by
    the Feature's reference and the property's name, before the Workspace's container is created.

**Out of scope:**

- several Features, their order, and options of the definition, each a later growth of the
  subset;
- the Feature properties of clause 11 that Brood refuses;
- local Features, tarball URLs, and private registries;
- image builds from a Dockerfile, Compose, lifecycle commands, and port forwarding;
- stopping and removing a Workspace, which the Backend does.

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
- **All Features at once, with order and options** — the order of `dependsOn`, `installsAfter`,
  and `overrideFeatureInstallOrder` is work of its own. One Feature proves the fetch and the build
  first.
- **Install several Features in the order the file names them** — the specification gives the
  object's order no meaning, so the same definition could install differently in VS Code.
- **Ignore a Feature property Brood does not act on** — a Feature asking for `privileged` or an
  `entrypoint` would start without it and fail later, as the second alternative.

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

- Positive: a definition with one Feature from a registry starts without Node.js on the host.
- Positive: every property Brood starts with is one it tests, Feature metadata included.
- Negative: a definition with several Features, options, a Dockerfile, or Compose is refused until
  the subset grows.
- Negative: a Feature whose metadata asks for more than `containerEnv` is refused, though VS Code
  would start it.
- Negative: where Brood's reading and the reference implementation differ, the same definition
  starts differently in VS Code and in Brood.
- Follow-ups: several Features with their order and options.
- Follow-ups: the Feature properties a NUC project's Features use, where they ask for more.

## Enforcement

The unit tests of `brood-devcontainer` parse JSON with comments, resolve each property and
variable of clauses 3 and 4, and refuse an unknown property by name. They parse a Feature's
reference and the lockfile's digest. They refuse by name a local Feature, a second Feature,
options, and a Feature property of clause 11. They cite this ADR with a `Verifies:` marker. The
integration test of `brood up` starts a Workspace from a definition with the GitHub CLI Feature in
the job `integration`. The structural test of the crate graph keeps the engine out of the crate.
