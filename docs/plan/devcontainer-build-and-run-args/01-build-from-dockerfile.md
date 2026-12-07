# Ticket: Start a Workspace from a Dockerfile

## What to build

The tracer bullet. `brood up` of a definition with `build.dockerfile` and `build.context` sends
the context as a tar archive to the engine's build API. It builds with the classic builder under
`brood-build:<hash>`, and starts the Workspace from it, Features and the host's IDs on top. A
second `brood up` of the same inputs starts from the held tag without a build; a changed
Dockerfile or context builds again. The build's output is a phase of `brood up` and of the API's
start.

## Acceptance criteria

- [ ] Given a definition with `build.dockerfile` and no `image`, when `brood up` runs, then the
  engine builds the image, and the Workspace runs from `brood-build:<hash>`.
- [ ] Given that Workspace removed, when `brood up` runs again with nothing changed, then no
  build runs, and the Workspace starts from the same tag.
- [ ] Given a change of the Dockerfile or of a file in the context, when `brood up` runs, then a
  new tag is built.
- [ ] Given a definition with both `image` and `build`, or with `build.cacheFrom`, or with the
  top-level `dockerFile`, when `brood up` runs, then it is refused by name before any call to
  the engine.
- [ ] Given a definition with `build` and a Feature, when `brood up` runs, then the Feature is
  installed on top of the built image.
- [ ] Given a Dockerfile whose build fails, when `brood up` runs, then it ends with the builder's
  message, and no tag is written.

## Read first

- Touches: `crates/brood-devcontainer/src/lib.rs`, `crates/brood-core/src/lib.rs`,
  `crates/brood-core/src/docker.rs`, `crates/brood-core/src/fake.rs`,
  `crates/brood-core/src/features.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-cli/tests/workspaces.rs`, `README.md`, `docs/ARCHITECTURE.md`
- ARC-images-built-from-dockerfile; API-devcontainer-json-subset-with-features;
  ARC-features-fetched-and-committed; ARC-host-ids-under-every-engine.
- G-23 of the specification.
- The maintainer accepted both ADRs on 2026-12-07. Their status flips in a commit of ADRs only,
  with the maintainer, on the branch that lands the first test citing them.
- Golden path: the derivation of a Features image and its tag, in `features.rs`.
- Seam: the fake Backend's tests in `brood-core`; the engine tests of Features in
  `crates/brood-cli/tests/workspaces.rs`, in CI.

## Blocked by

- None (can start immediately), once the plan has merged.

## Mode

with the human: the tracer bullet of a new path through the Backend, whose engine tests run in
CI alone, so no local test decides it before a push.
