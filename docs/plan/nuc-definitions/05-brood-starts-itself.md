# Ticket: brood up starts Brood's own repository

## What to build

`brood up` accepts `shutdownAction` and `hostRequirements`, names them as not acted on, and starts
Brood's own repository from its `.devcontainer/devcontainer.json`: its Features, its lifecycle
commands, its forwarded ports, and the shared logins. The Workspace has `gh`, `nuc`, and `cargo`,
and its git hooks are set as `postStartCommand` sets them.

## Acceptance criteria

- [ ] Given Brood's own repository, when the user runs `brood up` on it, then the Workspace runs
  and `gh`, `nuc`, and `cargo` answer in it.
- [ ] Given that Workspace, when the user asks git for `core.hooksPath`, then it is `.githooks`.
- [ ] Given a definition with `shutdownAction` and `hostRequirements`, when the user runs
  `brood up`, then Brood starts it and names both as not acted on.
- [ ] Given a definition with a property this spec does not add, such as `postAttachCommand`, when
  the user runs `brood up`, then Brood still refuses it by name.

Tested by: an integration test on the runner's Docker that starts this repository's definition and
checks the tools and the hooks setting.

## Read first

- Touches: `crates/brood-devcontainer/`, `crates/brood-cli/`, `.devcontainer/devcontainer.json`
- The spec `docs/plan/nuc-definitions/spec.md`.
- The ADRs of tickets 01 to 04.

## Blocked by

- docs/plan/nuc-definitions/02-features-options-order.md
- docs/plan/nuc-definitions/03-lifecycle-commands.md
- docs/plan/nuc-definitions/04-forward-ports.md

## Mode

with the human: it closes the subset Brood interprets for NUC projects, by the ADR that supersedes
API-brood-interprets-devcontainer-json.
