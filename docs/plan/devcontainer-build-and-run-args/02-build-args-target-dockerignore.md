# Ticket: Build arguments, a target stage, and the .dockerignore

## What to build

The build of ticket 01 takes `build.args` and `build.target`, each with variables substituted,
and both count in the tag's hash. The context's archive leaves out what a `.dockerignore` at its
root excludes, by Docker's rules of that file. A Dockerfile outside the context goes into the
archive under a name of Brood's own.

## Acceptance criteria

- [ ] Given `build.args` with `${localEnv:NAME}`, when `brood up` runs, then the build receives the
  substituted value as a build argument.
- [ ] Given `build.target` naming a stage, when `brood up` runs, then the image is that stage.
- [ ] Given a change of an argument or of the target alone, when `brood up` runs, then a new tag
  is built.
- [ ] Given a `.dockerignore` excluding a folder, when the archive is made, then the folder is not
  in it, and a change in it builds no new tag. A `!` line brings back what an earlier line
  excluded.
- [ ] Given a Dockerfile outside the context, when `brood up` runs, then the build finds it.

## Read first

- Touches: `crates/brood-devcontainer/src/lib.rs`, `crates/brood-core/src/` (the build module of
  ticket 01), `crates/brood-cli/tests/workspaces.rs`
- ARC-images-built-from-dockerfile, clauses 2 to 4.
- Golden path: the build of ticket 01.
- Seam: unit tests of the archive over a temporary folder; one engine test in CI with an argument
  and a target.

## Blocked by

- docs/plan/devcontainer-build-and-run-args/01-build-from-dockerfile.md

## Mode

unattended:

- Decided by test: the unit tests of the archive, the hash, and the parsing decide each
  criterion; the engine test confirms them in CI.
- Isolated: the build module and the reading of `build`; a wrong result costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red check or engine test in CI, reverted by its commit; the tests above
  prove it right.
- Stop: after three attempts at a criterion that stays red, or a rule of `.dockerignore` the
  unit tests cannot decide, the session leaves its state here and hands off.
