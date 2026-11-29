# Ticket: A Workspace keeps settings of its own while it shares the host's login

## What to build

`brood up --own-settings` gives a Workspace a Claude Code configuration folder of its own for
settings, plugins, and history, while its login stays the host's. Every other Workspace keeps
sharing the host's whole folder. The maintainer decided that access is never isolated, only
settings (SEC-claude-config-shared-by-default).

First find out how Claude Code rewrites `.credentials.json` on a token refresh. A rename onto a
bind-mounted file fails, so a mount of that one file may break the refresh. The result decides
the mechanism, recorded in a proposed ADR before the build.

## Acceptance criteria

- [ ] Given a Workspace started with `--own-settings`, when its settings change, then the host's
  settings and those of other Workspaces stay unchanged.
- [ ] Given a Workspace started with `--own-settings`, when Claude Code refreshes its token there,
  then the host and every other Workspace use the refreshed login.
- [ ] Given a Workspace started with `--own-settings`, when the user logs in on the host, then
  Claude Code in that Workspace is logged in without a step of its own.

## Read first

- Touches: `crates/brood-core/src/claude.rs`, `crates/brood-cli/`
- The ADR SEC-claude-config-shared-by-default.

## Blocked by

- None (can start immediately)

## Mode

with the human: it decides the mounts of credentials into a Workspace, which
OPS-agents-work-tickets-in-parallel never works unattended.
