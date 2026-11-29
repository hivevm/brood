# Ticket: brood-devcontainer reads a devcontainer.json into a model, a first subset

## What to build

A new crate `brood-devcontainer` finds the definition of a source folder, parses it as JSON with
comments, substitutes its variables, and resolves the first subset of properties into a model:
the image, the workspace mount and folder, the users, the environment, and the mounts. It refuses
a definition with any other property, naming each. It knows no engine.

## Acceptance criteria

- [ ] Given a folder whose `.devcontainer/devcontainer.json` holds comments, trailing commas, and
  an `image`, when Brood reads it, then the model holds the image, the workspace folder
  `/workspaces/<folder>`, and a bind mount of the folder there.
- [ ] Given a definition that sets `workspaceFolder`, `workspaceMount`, `remoteUser`,
  `containerUser`, `containerEnv`, `remoteEnv`, and `mounts`, when Brood reads it, then the model
  holds each as the definition says.
- [ ] Given a definition that uses `${localWorkspaceFolder}`, `${localWorkspaceFolderBasename}`,
  `${containerWorkspaceFolder}`, and `${localEnv:NAME:default}`, when Brood reads it, then each is
  substituted.
- [ ] Given a definition with `features` and `forwardPorts`, when Brood reads it, then it refuses
  with a message that names both.
- [ ] Given a folder with neither `.devcontainer/devcontainer.json` nor `.devcontainer.json`, when
  Brood reads it, then it fails with a message that names both paths.
- [ ] Given the workspace, when the structural test reads the crate graph, then
  `brood-devcontainer` depends on no workspace crate, `bollard`, or `tokio`.

Tested by: unit tests of `brood-devcontainer`; the structural test of the crate graph in
`brood-cli`.

## Read first

- Touches: `crates/brood-devcontainer/`, `crates/brood-cli/tests/crate_graph.rs`, `Cargo.toml`
- G-3 and G-13 of the specification. Glossary: Definition, Workspace.
- The ADRs API-brood-interprets-devcontainer-json and ARC-crates-with-devcontainer-model.

## Blocked by

- docs/plan/workspaces-and-agents/01-exec-tunnel-tracer-bullet.md

## Mode

with the human: it adds the crate that ARC-crates-with-devcontainer-model decides, and the
subset of API-brood-interprets-devcontainer-json.
