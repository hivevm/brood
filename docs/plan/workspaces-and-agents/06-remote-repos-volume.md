# Ticket: brood up clones a Git URL into the volume dc-projects

## What to build

`brood up <git-url>` creates the volume `dc-projects` if it is missing, clones the repository
into the subfolder named after it, and starts that subfolder as a Workspace, as ticket 05 does
for a local folder.

## Acceptance criteria

- [ ] Given a public Git URL of a repository with a `devcontainer.json`, when the user runs
  `brood up <git-url>`, then the volume `dc-projects` holds the clone in the subfolder `<repo>`,
  and a Workspace runs from it at `/workspaces/<repo>`.
- [ ] Given that clone, when the user runs `brood up <git-url>` again, then Brood reuses the clone
  and starts the Workspace, without a second clone.
- [ ] Given a URL that does not clone, when the user runs `brood up`, then Brood fails with git's
  reason and leaves no subfolder behind.

Tested by: an integration test clones a small public repository on the runner.

## Read first

- Touches: `crates/brood-core/`, `crates/brood-cli/`
- G-4 of the specification.
- The ADR ARC-workspace-paths-per-checkout, clause 5.

## Blocked by

- docs/plan/workspaces-and-agents/05-up-ls-use.md

## Mode

with the human: how the clone reaches the volume, by a helper container or by the engine's API,
is a decision the ticket takes, possibly as a proposed ADR.
