# SEC-claude-config-shared-by-default: Workspaces share the host's ~/.claude by default, isolated on request

- **Status:** 🟡 proposed
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, every command that creates a Workspace or starts Claude Code

## Context

Claude Code runs in each Workspace, interactively and headless (G-8). A NUC project mounts the
host's `~/.claude` into its container and sets `CLAUDE_CONFIG_DIR`, so login, settings, and memory
carry over. Brood starts the project's own definition with its mounts
([API-brood-interprets-devcontainer-json](API-brood-interprets-devcontainer-json.md)), so that
mount comes with it.

The credentials in `~/.claude` are an asset (*Threats*). A Workspace cloned from an untrusted Git
URL, with an agent in it, should not always see them. Memory is keyed by path
([ARC-workspace-paths-per-checkout](ARC-workspace-paths-per-checkout.md)), so sharing the
directory does not mix memory between Workspaces.

## Decision

We will leave the agent configuration as the Workspace's definition mounts it, and give each
Workspace a configuration folder of its own on the host when the user asks for isolation.

1. **Default.** Without a request for isolation, Brood must not add, remove, or change a mount of
   `~/.claude` that the Workspace's definition makes. A NUC project then shares the host's
   configuration. A definition without that mount shares none.
2. **Isolation.** When the user asks for isolation at `brood up`, `brood-core` must give the
   Workspace a configuration directory of its own. It must hold no file of the host's
   `~/.claude`.
3. **Visibility.** `brood ls` must show whether a Workspace shares the host's configuration or
   holds its own.
4. **The host's configuration.** The host's `~/.claude` is the folder the host's
   `CLAUDE_CONFIG_DIR` names, otherwise `$HOME/.claude`. A mount's source is compared with it
   after symbolic links are resolved, where the source exists.
5. **The own folder.** The isolated configuration is the host folder
   `$XDG_STATE_HOME/brood/claude/<name>`, otherwise `~/.local/state/brood/claude/<name>`, where
   `<name>` is the Workspace's name. `brood up` must create it with the mode `0700` and bind-mount
   it:
   - at the target of each mount of the definition whose source is the host's `~/.claude`, in
     place of that mount;
   - without such a mount, at the target the definition's `containerEnv` gives in
     `CLAUDE_CONFIG_DIR`;
   - without either, at `/brood/claude`, with `CLAUDE_CONFIG_DIR` set to it in the container.

   Brood must not delete the folder. It outlives the Workspace's container, and a Workspace of
   the same name finds it again.
6. **What isolation refuses and drops.** Under isolation, a mount of the definition whose source
   lies inside the host's `~/.claude` must be left out. A bind mount whose source holds the
   host's `~/.claude`, the workspace mount included, must make `brood up` refuse before any call
   to the engine, naming the mount.
7. **Record.** `brood up` must label the container `brood.claude` with `shared` when a mount of
   its definition reaches the host's `~/.claude`, `isolated` under isolation, and `none`
   otherwise. `brood ls` must show the label. `brood up` on an existing Workspace must refuse a
   request whose isolation differs from the label, and name the removal of its container. A
   container without the label counts as started without isolation.

**Out of scope:**

- how the user logs in in an isolated folder: Claude Code asks there, as on a new machine;
- removing an isolated folder;
- files of the agent configuration outside `~/.claude`, such as `~/.claude.json` where no
  `CLAUDE_CONFIG_DIR` is set;
- the credentials of git and `gh`.

## Latitude

None.

## Alternatives considered

- **Isolation by default** — every Workspace would need its own login, and NUC projects would
  behave differently in Brood than in VS Code.
- **Always share, no isolation** — exposes the credentials to every repository a user clones.
- **Copy the credentials into each Workspace** — a copy outlives its revocation on the host.
- **A named volume per Workspace** — the engine holds it out of the user's sight, and `docker rm
  -v` or a prune removes it with a login the user did not mean to lose. A host folder can be
  read, backed up, and removed by the user.
- **A tmpfs** — every start of the container would ask for a new login.
- **Covering `.claude` inside a mounted home** — a link or a second mount of the same folder
  reaches the files again, so isolation refuses such a mount instead.

## Sources / Prior art

- Claude Code, *Settings* and `CLAUDE_CONFIG_DIR` —
  <https://docs.claude.com/en/docs/claude-code/settings>.
- NUC's `.devcontainer/devcontainer.json`, which mounts the host's `~/.claude`.

## Consequences

- Positive: a NUC project works in Brood as in VS Code, logged in once.
- Negative / trade-offs: by default, every agent in a Workspace can read the host's credentials.
  Isolation is a step the user has to take.
- Negative / trade-offs: an isolated folder stays on the host after its Workspace is gone, and a
  later Workspace of the same name inherits its login.
- Negative / trade-offs: a definition that mounts the whole home directory cannot be isolated.
- Follow-ups: whether a Workspace from a Git URL asks for isolation by default.
- Follow-ups: a command that removes an isolated folder with its Workspace.

## Enforcement

The integration test of the agents' ticket starts one shared and one isolated Workspace and
checks the mounts of clauses 1 and 2. Unit tests of `brood-core` check the mounts, refusals, and
labels of clauses 4 to 7. Both cite this ADR with a `Verifies:` marker. Until that ticket lands,
this ADR stays proposed.
