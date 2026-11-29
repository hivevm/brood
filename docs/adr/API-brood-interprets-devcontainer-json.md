# API-brood-interprets-devcontainer-json: Brood interprets devcontainer.json itself, a named subset that grows, and refuses the rest

- **Status:** ⚪ superseded by [API-devcontainer-json-subset-with-features](API-devcontainer-json-subset-with-features.md)
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace

## Context

A Workspace is a Dev Container whose definition is a `devcontainer.json` (G-3). The Dev Container
specification defines that file. Its reference implementation is the `devcontainer` CLI of the Dev
Containers project, a Node.js program. VS Code and Codespaces each carry their own
implementation.

The maintainer wants a host to need neither Node.js nor another implementation of the
specification (*Constraints*). Brood already speaks the Docker API through its Backend
([ARC-backends-behind-one-trait](ARC-backends-behind-one-trait.md)). Pulling an image and creating
a container with mounts, a user, and environment variables are calls of that API.

The specification is large: Features, Compose, lifecycle commands, port forwarding, and image
builds. Most Workspaces of the first users run a prebuilt image such as
`mcr.microsoft.com/devcontainers/base`. A subset covers them, and the subset can grow one property
at a time.

A Workspace that starts while silently ignoring part of its definition behaves unlike the same
definition in VS Code. Its user finds out only when something is missing.

## Decision

We will read `devcontainer.json` in Brood's own crate and start the container through the
Backend, interpreting a named subset of properties and refusing every other one.

1. **Own reading.** The crate `brood-devcontainer` must find, parse, and resolve a definition.
   `brood-core` must start the container from its result through the Backend. Brood must not
   call the `devcontainer` CLI or any other implementation of the specification.
2. **Finding.** A definition is `.devcontainer/devcontainer.json` in the source folder, otherwise
   `.devcontainer.json`. The file is JSON with comments and trailing commas.
3. **Subset.** The first subset is `name`, `image`, `workspaceFolder`, `workspaceMount`,
   `remoteUser`, `containerUser`, `containerEnv`, `remoteEnv`, and `mounts`.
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

**Out of scope:**

- image builds from a Dockerfile, Features, Compose, lifecycle commands, and port forwarding, each
  a later growth of the subset;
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

## Sources / Prior art

- The Dev Container JSON reference: <https://containers.dev/implementors/json_reference/>.
- The Dev Container specification and its variables:
  <https://containers.dev/implementors/spec/>.
- The `devcontainer` CLI, the reference implementation: <https://github.com/devcontainers/cli>.
- DevPod, which reads `devcontainer.json` in Go without Node.js:
  <https://github.com/loft-sh/devpod>.

## Consequences

- Positive: `brood` is one binary plus its Brood Server; a host needs only a container engine.
- Positive: every property Brood starts with is one it tests.
- Negative: a definition with Features, a Dockerfile, or Compose is refused until the subset grows.
- Negative: where Brood's reading and the reference implementation differ, the same definition
  starts differently in VS Code and in Brood.

## Enforcement

The unit tests of `brood-devcontainer` parse JSON with comments, resolve each property and
variable of clauses 3 and 4, and refuse an unknown property by name. They cite this ADR with a
`Verifies:` marker. The integration test of `brood up` starts a Workspace from a definition in the
job `integration`. The structural test of the crate graph keeps the engine out of the crate.
