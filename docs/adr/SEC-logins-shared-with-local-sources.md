# SEC-logins-shared-with-local-sources: A local folder's Workspace shares the host's Claude Code and gh logins, a Git URL's only on request

- **Status:** ⚪ superseded by SEC-logins-chosen-by-profile
- **Date:** 2026-12-17
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, every command that creates a Workspace or starts Claude Code

## Context

Claude Code runs in each Workspace, interactively and headless (G-8), and agents there use `gh`
for GitHub. A login kept inside a container is lost with it and asked for again in each
Workspace. A bind of the host's login folders lets one login on the host serve every Workspace.

The credentials are an asset (*Threats & Forbidden Actions*). A mounted login is a file every
process of the Workspace can read and send away. A local folder holds code the user has on the
host. A repository started by its Git URL may be code nobody on the host has read, and the
specification trusts it with nothing beyond its own Workspace. Its agents would run with the
host's access to Claude and GitHub.

[SEC-lifecycle-and-host-commands §4](SEC-lifecycle-and-host-commands.md) sets a Git URL apart in
the same way: its `initializeCommand` runs on the host only with `--allow-host-command`. A clone
into a host folder that is started again by its folder counts as a local folder there.

A Definition can reach a login itself: a NUC project binds `~/.claude`, and a bind of the home
folder holds both logins. Through the container engine's socket, a Workspace can start a
container that binds a login and read it there (Q-1). Memory of Claude Code is keyed by path
([ARC-workspace-paths-and-clone-targets](ARC-workspace-paths-and-clone-targets.md)), so a shared
folder does not mix memory between Workspaces.

The maintainer chose on 2026-12-07 to share the logins with local folders alone, to share them
with a Git URL's Workspace by `--share-logins`, and to refuse a Git URL's own bind of a login.

## Decision

We will share the host's Claude Code and `gh` logins with a local folder's Workspace, and with a
Git URL's only on request.

1. **The host's folders.** The host's Claude Code configuration is the folder the host's
   `CLAUDE_CONFIG_DIR` names, otherwise `$HOME/.claude`. The host's `gh` configuration is the
   folder `GH_CONFIG_DIR` names, otherwise `$XDG_CONFIG_HOME/gh`, otherwise `$HOME/.config/gh`, as
   `gh` itself looks it up. A mount's source is compared with them after symbolic links are
   resolved, where the source exists.
2. **Sources.** A local folder's new Workspace shares the logins. A Git URL's shares them, cloned
   into the volume or by `--into`, where the user asks for it. `brood up --share-logins` and the
   API's `shareLogins` ask for it. Any other Git URL's Workspace has them withheld. A clone in a
   host folder started again by its folder is a local folder.
3. **Shared.** Where the logins are shared, these hold:
   - A host folder that is no absolute path, or that nothing names, makes `brood up` refuse.
   - Brood must not remove or change a mount of the definition. A definition that mounts one of
     the host's folders keeps that mount, and Brood adds none for that folder.
   - For each of the two folders the definition does not mount, `brood up` must add a bind mount
     of it, writable. It lies at the target the definition's `containerEnv` gives in
     `CLAUDE_CONFIG_DIR` or `GH_CONFIG_DIR`. Without one, it lies at `/brood/claude` or
     `/brood/gh`, with the variable set to it in the container.
   - `brood up` must refuse before any call to the engine, naming the cause, in three cases. The
     definition mounts another source at such a target. The two targets are one. One target lies
     in the other. It must refuse a definition whose `remoteEnv` sets `CLAUDE_CONFIG_DIR` or
     `GH_CONFIG_DIR` too: the processes Brood starts would look for the login elsewhere.
   - Before it creates or starts the container, `brood up` must create each missing host folder
     with the mode `0700`. The engine refuses a bind of a missing source.
4. **Withheld.** Where the logins are withheld, Brood adds no mount and no variable for them, and
   creates no host folder. A new container so made is named in the phase `logins-withheld`.
   `brood up` must refuse, before any call to the engine, naming the cause and `--share-logins`:
   - a mount of the definition from the host whose source is a login folder, lies in one, or
     holds one. A mount from the host is a bind, or a volume whose source is an absolute path.
     Each folder of clause 1 counts, the one a variable names and the default beside it. Paths
     compare with `..` removed and the symbolic links of their deepest existing folder resolved;
   - such a mount whose source is no absolute path, since the engine's view of it is unknown;
   - such a mount where no login folder can be told, since neither its variable nor `HOME` is
     set;
   - a `${localEnv:...}` of a variable in which `gh` or Claude Code takes a login: `GH_TOKEN`,
     `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GITHUB_ENTERPRISE_TOKEN`, `ANTHROPIC_API_KEY`,
     `ANTHROPIC_AUTH_TOKEN`, and `CLAUDE_CODE_OAUTH_TOKEN`.
5. **Kept.** A Workspace keeps the mounts its container was created with. A start of an existing
   container changes none, whatever it is asked.
6. **Engine.** For every source, `brood up` must refuse a mount from the host that reaches the
   container engine's socket, before any call to the engine (Q-1). The socket is the one
   `DOCKER_HOST` names, and each of Docker's and Podman's usual places that exists, rootful and
   rootless. A mount reaches it where its source is the socket or a folder that holds it. Through
   the engine, a Workspace starts a container that binds a login, and reads it there.

**Out of scope:**

- separate settings for a Workspace with shared access;
- a list of trusted URLs, or a configuration file that holds one;
- a broker that keeps the tokens on the host and lends their use, and a firewall for a
  Workspace's network;
- a mount of other host folders by a Git URL's definition, such as `~/.ssh`, and a
  `${localEnv:...}` of other variables of the host;
- an engine reached by TCP, which no mount reaches;
- a login the host keeps in the macOS keychain or a keyring;
- `gh` as git's credential helper, and `~/.claude.json` where no `CLAUDE_CONFIG_DIR` is set;
- a switch for the logins in the web UI.

## Latitude

None.

## Alternatives considered

- **Share with every Workspace, with no way to keep the logins out** — an earlier decision
  mounted the host's Claude Code and `gh` folders into every Workspace and forbade any Workspace
  without them, so one login served all. It did not stand: an agent in a repository nobody on the
  host read runs with the host's access to Claude and GitHub.
- **Leave the mounts to the Definition, isolate on request** — a Definition without the mounts
  asks for a login in every Workspace.
- **A list of trusted URL prefixes** — such as the maintainer's organisation. Kinder to one's
  own repositories, but a configuration Brood does not have, to keep and to get right.
- **Leave out a Git URL's own bind of a login without a word** — the Workspace would start
  without part of its Definition, and its user would learn of it only by what fails.
- **Isolate settings, share only the credentials file** — a bind of `.credentials.json` into a
  folder of the Workspace's own. A file replaced by a rename cannot replace a mount point, so a
  token refresh may not survive it.
- **A broker on the host that lends the use of a token** — the token never enters the Workspace.
  It needs a proxy for Claude Code and a credential helper for git, and whether a subscription's
  login works through a proxy is not known.
- **A firewall in each Workspace** — limits where a token can go, but needs `NET_ADMIN` and a list
  of hosts to keep.
- **Pass tokens as variables, or copy them** — a copy outlives its revocation on the host, and a
  login in one Workspace would not reach the others.

## Sources / Prior art

- Claude Code, *Settings* and `CLAUDE_CONFIG_DIR` —
  <https://docs.claude.com/en/docs/claude-code/settings>.
- GitHub CLI, `gh help environment`: `GH_CONFIG_DIR`, `XDG_CONFIG_HOME` —
  <https://cli.github.com/manual/gh_help_environment>.
- NUC's `.devcontainer/devcontainer.json`, which mounts the host's `~/.claude`.
- [SEC-lifecycle-and-host-commands](SEC-lifecycle-and-host-commands.md), whose request for a Git
  URL's host command this follows.

## Consequences

- Positive: an agent in a repository started by its URL reads neither the host's login folders
  nor its login variables, nor reaches the engine to read them, unless the user asks for it.
- Positive: one login on the host still serves every local folder's Workspace.
- Negative / trade-offs: a Git URL's Workspace asks for its own login, which stays in its
  container and is lost with it. `--share-logins` is one more option to remember.
- Negative / trade-offs: a NUC project started by its URL is refused without `--share-logins`,
  since its definition binds `~/.claude`.
- Negative / trade-offs: the web UI starts a Git URL without the logins, since it offers no
  switch.
- Negative / trade-offs: settings and plugins are shared with the login, and under a rootful
  engine a root container user can leave files in a shared folder that the host's user cannot
  rewrite.
- Negative / trade-offs: `--allow-host-command` without `--share-logins` runs the definition's
  `initializeCommand` on the host, which can read the logins there.
- Negative / trade-offs: a container keeps the mounts it was created with (clause 5). A Git URL's
  Workspace created with the logins keeps them until its container is removed, and
  `--share-logins` on an existing container changes nothing.
- Negative / trade-offs: a clone made by `--into` and started again by its folder shares the
  logins, as a local folder does.
- Negative / trade-offs: a local folder's Definition that binds the engine's socket, or a folder
  that holds it such as `$XDG_RUNTIME_DIR`, is refused.
- Follow-ups: a broker that keeps the tokens on the host; a switch in the web UI.

## Enforcement

Unit tests of `brood-core` check clauses 1 to 4 and 6, in `crates/brood-core/src/claude.rs`,
`crates/brood-core/src/socket.rs`, and `crates/brood-core/src/workspace.rs`:

- A local folder's Workspace gets the mounts.
- A Git URL's, in the volume and in a host folder, gets none and is named in the phase, unless
  the request shares them.
- Each refusal of clause 4 is tested, by a bind, an object, a workspace mount, a link, and a `..`.
- A mount of the engine's socket is refused for both kinds of source.

A test of the API in `crates/brood-api/tests/api.rs` starts a Git URL with and without
`shareLogins`. The integration test `crates/brood-cli/tests/claude.rs` checks the shared mounts
in a container. Each cites this ADR with a `Verifies:` marker.
