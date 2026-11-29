# Ticket: brood up runs the lifecycle commands, and the host command only for a local folder

## What to build

`brood up` runs `onCreateCommand` and `postCreateCommand` once per new container and
`postStartCommand` at each start, in the container as the Workspace's user, in the three forms of
the specification: a string through a shell, an array without one, and an object whose entries run
in parallel. It reports each command's output and fails `brood up` on a command that fails, naming
it. `initializeCommand` runs on the host before the container is created, for a local folder only;
for a Git URL, `brood up` refuses it unless `--allow-host-command` is given.

A proposed ADR decides the host command's rule and how a failing command ends `brood up`.

## Acceptance criteria

- [ ] Given a definition with `postCreateCommand` as an object of two entries, when the user runs
  `brood up` on a new Workspace, then both run once in the container as its user.
- [ ] Given that Workspace stopped, when the user runs `brood up` again, then `postStartCommand`
  runs and `postCreateCommand` does not.
- [ ] Given a local folder whose definition has `initializeCommand`, when the user runs
  `brood up`, then it runs on the host before the container is created.
- [ ] Given a Git URL whose definition has `initializeCommand`, when the user runs `brood up`
  without `--allow-host-command`, then Brood refuses it by name before cloning runs anything.
- [ ] Given a lifecycle command that fails, when the user runs `brood up`, then Brood names the
  command and its status.

Tested by: unit tests of the three forms without an engine; an integration test on the runner's
Docker with each kind of command.

## Read first

- Touches: `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-cli/`,
  `crates/brood-api/`
- The spec `docs/plan/nuc-definitions/spec.md`.
- The Dev Container reference, lifecycle scripts —
  <https://containers.dev/implementors/json_reference/#lifecycle-scripts>.
- The start's phases in `docs/API.md`, which grow by the commands.

## Blocked by

- None (can start immediately)

## Mode

with the human: the host command runs code of a repository on the user's machine.
