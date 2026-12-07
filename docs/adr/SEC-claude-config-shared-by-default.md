# SEC-claude-config-shared-by-default: Every Workspace shares the host's Claude Code and gh logins, never isolated

- **Status:** ⚪ superseded by [SEC-logins-shared-with-local-sources](SEC-logins-shared-with-local-sources.md)
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, every command that creates a Workspace or starts Claude Code

## Context

Claude Code runs in each Workspace, interactively and headless (G-8), and agents there use `gh`
for GitHub. A NUC project mounts the host's `~/.claude` into its container and sets
`CLAUDE_CONFIG_DIR`, so login, settings, and memory carry over. Brood starts the project's own
definition with its mounts
([API-brood-interprets-devcontainer-json](API-brood-interprets-devcontainer-json.md)), so that
mount comes with it. A definition without that mount, and every definition for `gh`, leaves the
login inside the container, where it is lost with the container and asked for again in each
Workspace.

The maintainer decided that the logins are always shared: one login on the host serves every
Workspace, and no Workspace is cut off from it. Separate settings for a Workspace may come later,
but never separate access.

The credentials are an asset (*Threats*). Sharing them means every agent in every Workspace can
read them, including in a repository cloned from an untrusted Git URL. The maintainer accepts
that. Memory is keyed by path
([ARC-workspace-paths-per-checkout](ARC-workspace-paths-per-checkout.md)), so sharing the
directory does not mix memory between Workspaces.

## Decision

We will mount the host's Claude Code and `gh` configurations into every Workspace that lacks
them, and offer no way to keep them out.

1. **The host's folders.** The host's Claude Code configuration is the folder the host's
   `CLAUDE_CONFIG_DIR` names, otherwise `$HOME/.claude`. The host's `gh` configuration is the
   folder `GH_CONFIG_DIR` names, otherwise `$XDG_CONFIG_HOME/gh`, otherwise `$HOME/.config/gh`, as
   `gh` itself looks it up. A host folder that is no absolute path, or that nothing names, makes
   `brood up` refuse. A mount's source is compared with them after symbolic links are resolved,
   where the source exists.
2. **Kept.** Brood must not remove or change a mount of the definition. A definition that mounts
   one of the host's folders keeps that mount, and Brood adds none for that folder.
3. **Added.** For each of the two folders the definition does not mount, `brood up` must add a
   bind mount of it, writable:
   - at the target the definition's `containerEnv` gives in `CLAUDE_CONFIG_DIR` or
     `GH_CONFIG_DIR`;
   - without one, at `/brood/claude` or `/brood/gh`, with the variable set to it in the container.
4. **Refused.** `brood up` must refuse before any call to the engine, naming the cause, when:
   - the definition mounts another source at the target of clause 3;
   - both added mounts would share a target, or one would lie inside the other;
   - the definition's `remoteEnv` sets `CLAUDE_CONFIG_DIR` or `GH_CONFIG_DIR`. The processes Brood
     starts would then look for the login elsewhere.
5. **Created.** Before it creates or starts the container, `brood up` must create each missing
   host folder of clause 1 with the mode `0700`. That holds whether the definition or Brood mounts
   it, since the engine refuses a bind mount of a missing source.
6. **No isolation.** No command or option of Brood may start a Workspace without the access of
   clauses 2 and 3.

**Out of scope:**

- separate settings for a Workspace with shared access, which needs to know how Claude Code
  rewrites its credentials file;
- a login the host keeps outside these folders, in the macOS keychain or a keyring. The first
  login in a Workspace then writes it into the shared folder;
- making `gh` git's credential helper in the container;
- `~/.claude.json` where no `CLAUDE_CONFIG_DIR` is set;
- adding the mounts to a Workspace whose container already exists.

## Latitude

None.

## Alternatives considered

- **Leave the mounts to the definition, isolate on request** — the earlier text of this ADR. A
  definition without the mounts asks for a login in every Workspace, and isolation cuts a
  Workspace off from access the maintainer wants everywhere.
- **Isolate settings, share only the credentials file** — a bind mount of
  `.credentials.json` into a folder of the Workspace's own. Whether a token refresh survives it is
  unknown, since a file replaced by a rename cannot replace a mount point. Left for later.
- **Pass tokens as variables (`GH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`)** — a copy that outlives its
  revocation on the host, and a login in a Workspace would not reach the others.
- **Copy the credentials into each Workspace** — a copy outlives its revocation on the host.

## Sources / Prior art

- Claude Code, *Settings* and `CLAUDE_CONFIG_DIR` —
  <https://docs.claude.com/en/docs/claude-code/settings>.
- GitHub CLI, `gh help environment`: `GH_CONFIG_DIR`, `XDG_CONFIG_HOME` —
  <https://cli.github.com/manual/gh_help_environment>.
- NUC's `.devcontainer/devcontainer.json`, which mounts the host's `~/.claude`.

## Consequences

- Positive: one login on the host, in Claude Code or `gh`, serves every Workspace, with or
  without a NUC definition, and survives the removal of a container.
- Negative / trade-offs: every agent in every Workspace can read the host's credentials of Claude
  Code and GitHub. No option protects a Workspace from an untrusted repository.
- Negative / trade-offs: settings and plugins are shared as well as the login.
- Negative / trade-offs: under a rootful engine, files a container user writes into a shared
  folder belong to that user on the host. A root container user can leave files the host's own
  Claude Code cannot rewrite. Rootless Podman maps them back to the host's user.
- Negative / trade-offs: a Workspace created before this decision lacks the added mounts until
  its container is removed and started again.
- Follow-ups: separate settings for a Workspace with shared access.
- Follow-ups: `gh` as git's credential helper in a Workspace.

## Enforcement

The integration test of the agents' ticket starts two Workspaces. One definition mounts neither
folder, the other mounts the Claude Code configuration itself. The test checks the mounts of
clauses 2 and 3, and a file of each folder as the container sees it. Unit tests of `brood-core`
check clauses 1 to 5. Both cite this ADR with a `Verifies:` marker. Until that ticket lands, this
ADR stays proposed.
