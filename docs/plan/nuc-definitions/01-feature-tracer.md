# Ticket: brood up installs one Feature from a registry into a cached image

## What to build

The tracer bullet of Features. A definition that names one Feature without options, such as
`ghcr.io/devcontainers/features/github-cli:1`, starts as a Workspace from an image derived from
its `image`, with the Feature installed. A second Workspace of an equal definition starts from that
image without installing again. `devcontainer-lock.json`, where it exists, gives the Feature's
digest.

Before the work, a proposed ADR decides how a Feature reaches Brood without TLS in `brood` (a
helper container of a pinned image that fetches it into a volume) and how the image is built
through the Backend (a commit of a container, or the engine's build). It supersedes
API-brood-interprets-devcontainer-json to add `features` to the subset.

## Acceptance criteria

- [ ] Given a definition with the GitHub CLI Feature, when the user runs `brood up`, then the
  Workspace runs with `gh` on its user's `PATH`.
- [ ] Given that Workspace, when a second folder with an equal definition is brought up, then it
  starts from the same derived image and installs no Feature again.
- [ ] Given a `devcontainer-lock.json` that pins the Feature to a digest, when the user runs
  `brood up`, then that digest is installed.
- [ ] Given a Feature reference that is no OCI reference, such as `./local-feature`, when the user
  runs `brood up`, then Brood refuses it by name before any call to the engine.

Tested by: unit tests of the reference and the image's tag without an engine; an integration test
on the runner's Docker that installs the GitHub CLI Feature twice.

## Read first

- Touches: `crates/brood-devcontainer/`, `crates/brood-core/`
- The spec `docs/plan/nuc-definitions/spec.md`.
- The ADRs API-brood-interprets-devcontainer-json and ARC-git-urls-cloned-by-helper, whose helper
  pattern this follows.
- The golden path of a Git URL in `crates/brood-core/src/git.rs` and its tests.

## Blocked by

- None (can start immediately)

## Mode

with the human: it decides how code from a registry reaches the host and a Workspace, by an ADR
the maintainer decides first.
