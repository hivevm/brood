# SEC-claude-config-shared-by-default: Workspaces share the host's ~/.claude by default, isolated on request

- **Status:** 🟡 proposed
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, every command that creates a Workspace or starts Claude Code

## Context

Claude Code runs in each Workspace, interactively and headless (G-8). A NUC project mounts the
host's `~/.claude` into its container and sets `CLAUDE_CONFIG_DIR`, so login, settings, and memory
carry over. Brood starts the project's own definition through the `devcontainer` CLI
([API-devcontainer-cli-starts-workspaces](API-devcontainer-cli-starts-workspaces.md)), so that
mount comes with it.

The credentials in `~/.claude` are an asset (*Threats*). A Workspace cloned from an untrusted Git
URL, with an agent in it, should not always see them. Memory is keyed by path
([ARC-workspace-paths-per-checkout](ARC-workspace-paths-per-checkout.md)), so sharing the
directory does not mix memory between Workspaces.

## Decision

We will leave the agent configuration as the Workspace's definition mounts it, and give each
Workspace an isolated `~/.claude` when the user asks for it.

1. **Default.** Without a request for isolation, Brood must not add, remove, or change a mount of
   `~/.claude` that the Workspace's definition makes. A NUC project then shares the host's
   configuration. A definition without that mount shares none.
2. **Isolation.** When the user asks for isolation at `brood up`, `brood-core` must give the
   Workspace a configuration directory of its own. It must hold no file of the host's
   `~/.claude`.
3. **Visibility.** `brood ls` must show whether a Workspace shares the host's configuration or
   holds its own.

**Out of scope:**

- how the isolated directory is provided, and how the user logs in there;
- the credentials of git and `gh`.

## Latitude

None.

## Alternatives considered

- **Isolation by default** — every Workspace would need its own login, and NUC projects would
  behave differently in Brood than in VS Code.
- **Always share, no isolation** — exposes the credentials to every repository a user clones.
- **Copy the credentials into each Workspace** — a copy outlives its revocation on the host.

## Sources / Prior art

- Claude Code, *Settings* and `CLAUDE_CONFIG_DIR` —
  <https://docs.claude.com/en/docs/claude-code/settings>.
- NUC's `.devcontainer/devcontainer.json`, which mounts the host's `~/.claude`.

## Consequences

- Positive: a NUC project works in Brood as in VS Code, logged in once.
- Negative / trade-offs: by default, every agent in a Workspace can read the host's credentials.
  Isolation is a step the user has to take.
- Follow-ups: whether a Workspace from a Git URL asks for isolation by default.

## Enforcement

The integration test of the agents' ticket starts one shared and one isolated Workspace and
checks the mounts of clauses 1 and 2. It cites this ADR with a `Verifies:` marker. Until that
ticket lands, this ADR stays proposed.
