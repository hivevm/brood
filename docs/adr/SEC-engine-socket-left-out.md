# SEC-engine-socket-left-out: A Workspace gets the logins the user chose and never the engine's socket, whose mount Brood leaves out

- **Status:** ⚪ superseded by SEC-logins-for-trusted-urls
- **Date:** 2026-12-18
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code
- **Supersedes:** [SEC-logins-chosen-by-profile](SEC-logins-chosen-by-profile.md)

## Context

Claude Code runs in each Workspace (G-8), and agents there use `gh`. The host's own folders
for both are `~/.claude` and `~/.config/gh`.

Those folders hold more than a login. `~/.claude` also holds the settings, the plugins, and the
transcripts of every project on the host. Every process of a Workspace can read and write them. The
choice is all or nothing: the user's full access to Claude and GitHub, or none.

Claude Code and `gh` each keep a login in one folder, which `CLAUDE_CONFIG_DIR` and `GH_CONFIG_DIR`
name. Anthropic documents a folder for each account. So a folder of Brood's own carries a login
without a change to either program.

The credentials are an asset, and one Workspace is trusted with another's only as far as the user
configured it (*Threats & Forbidden Actions*). A Definition can reach a login itself: a NUC project
binds `~/.claude`. Such a bind lies where a profile's folder belongs, and it would defeat the
choice.

On 2026-12-17 the maintainer asked for logins that Brood provides and maps into the Dev Container.
The maintainer chose three things:

- a profile takes the place of a Definition's own mount of the login;
- without a setting, all stays as it was;
- a Git URL never gets a profile unless the request names it.

A mount of the container engine's socket reaches every login, and the host with it. The superseded
ADR refused each Definition with such a mount. On 2026-12-18 that refused a project whose Definition
mounts Podman's socket for use in VS Code:

```text
source=${localEnv:XDG_RUNTIME_DIR}/podman/podman.sock,target=/var/run/docker.sock,type=bind
```

The refusal protects nothing that leaving the mount out does not (Q-1). The maintainer chose that
the Workspace starts without the mount, and that Brood says so. All other clauses of the superseded
ADR stand here unchanged, under their numbers.

## Decision

We will let the user choose each new Workspace's logins, from the host, a profile, or none, and
leave out mounts of the engine's socket.

1. **The host's folders.** The host's Claude Code configuration is the folder the host's
   `CLAUDE_CONFIG_DIR` names, otherwise `$HOME/.claude`. The host's `gh` configuration is the
   folder `GH_CONFIG_DIR` names, otherwise `$XDG_CONFIG_HOME/gh`, otherwise `$HOME/.config/gh`, as
   `gh` itself looks it up. A mount's source is compared with them after symbolic links are
   resolved, where the source exists.
2. **Choice.** The choice is `host`, `none`, or the name of a profile. `brood up --logins <choice>`
   and the API's `logins` make it for one Workspace. `--share-logins` and `shareLogins` stay and
   mean `host`. Without one of them, these hold:
   - A local folder's new Workspace gets the default of clause 8.
   - A Git URL's gets `none`, cloned into the volume or by `--into`, whatever the default is.
   - A clone in a host folder started again by its folder is a local folder.
3. **Shared.** Where the choice is `host`, these hold:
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
4. **Withheld.** Where the choice is `none`, Brood adds no mount and no variable for the logins, and
   creates no host folder. A new container so made is named in the phase `logins-withheld`.
   `brood up` must refuse, before any call to the engine, naming the cause and `--logins`:
   - a mount of the definition from the host whose source is a login folder, lies in one, or
     holds one. A mount from the host is a bind, or a volume whose source is an absolute path.
     Each folder of clause 1 counts, the one a variable names and the default beside it. So does
     the folder of the profiles (clause 7). Paths compare with `..` removed and the symbolic links
     of their deepest existing folder resolved;
   - such a mount whose source is no absolute path, since the engine's view of it is unknown;
   - such a mount where no login folder can be told, since neither its variable nor `HOME` is
     set;
   - a `${localEnv:...}` of a variable in which `gh` or Claude Code takes a login: `GH_TOKEN`,
     `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GITHUB_ENTERPRISE_TOKEN`, `ANTHROPIC_API_KEY`,
     `ANTHROPIC_AUTH_TOKEN`, and `CLAUDE_CODE_OAUTH_TOKEN`.
5. **Kept.** A Workspace keeps the mounts its container was created with. A start of an existing
   container changes none, whatever it is asked. The label `brood.logins` on the container names
   the choice it was created with.
6. **Engine.** No Workspace gets the container engine's socket (Q-1). Through the engine, a
   Workspace starts a container that binds a login, and reads it there. These hold for every source:
   - The socket is the one `DOCKER_HOST` names, and each of Docker's and Podman's usual places that
     exists, rootful and rootless. Paths compare with symbolic links resolved.
   - Where the source of a mount in the Definition's `mounts` is the socket itself, Brood must leave
     that mount out of the container. `brood up` and the API's start must name it in the phase
     `not-applied`, by its source and its target.
   - Where the source is a folder that holds the socket, `brood up` must refuse the Definition
     before any call to the engine. The same holds for a `workspaceMount` that reaches the socket.
   - Brood must keep the Definition's variables as written, a `DOCKER_HOST` in `containerEnv`
     included.
7. **Profiles.** A profile is the folder `brood/logins/<name>` under `$XDG_CONFIG_HOME`, else under
   `~/.config`. It holds the folders `claude` and `gh`, each with the mode `0700`. A name has 1 to
   32 characters out of `a-z`, `0-9`, and `-`, starts with a letter, and is neither `host` nor
   `none`. Brood must make a profile only where the user asks for it. A choice that names no
   profile must be refused by name.
8. **Default.** The setting `logins.default` names the default choice
   ([API-settings-kept-in-one-file](API-settings-kept-in-one-file.md)). Unset, it is `host`.
9. **Given by a profile.** Where the choice is a profile, its two folders take the place of the
   host's:
   - Clause 3 holds for them, except that Brood must replace a mount of the Definition whose source
     is one of the host's folders. The profile's folder lies at the same target then, writable. The
     phase `logins-replaced` names each such mount.
   - Each refusal of clause 4 holds for what remains of the Definition.
   - Brood must not edit the `devcontainer.json`.
10. **Signing in.** The user signs in inside a Workspace of the profile, with `claude` and
    `gh auth login`. The folders are writable, so that login serves each Workspace of the profile.
    Where a profile holds no login of one of the two, `brood up` must say so in the phase
    `logins-missing`, and start the Workspace all the same.
11. **No secret passes through Brood.** Brood must not read, copy, print, or log the content of a
    login's file, nor send it through the API. It tests for the file alone.
12. **Managed in both places.** `brood logins` lists, makes, and removes profiles. The API offers
    the same, and the web UI the choice at each start. Brood must refuse to remove a profile that a
    Workspace's container names, running or not.

**Out of scope:**

- a profile changed in an existing container;
- settings, plugins, or memory copied from the host into a profile, or between profiles;
- a default for Git URLs, a list of trusted URLs, and a choice made by a `devcontainer.json`;
- tokens given as variables, and limits of a token's rights, which the user sets where it is made;
- a broker that keeps the tokens on the host and lends their use, and a firewall for a
  Workspace's network;
- a mount of other host folders by a Git URL's definition, such as `~/.ssh`, and a
  `${localEnv:...}` of other variables of the host;
- an engine reached by TCP, which no mount reaches;
- a switch that gives a Workspace the engine's socket, which Q-1 forbids;
- a login the host keeps in the macOS keychain or a keyring;
- `gh` as git's credential helper, and `~/.claude.json` where no `CLAUDE_CONFIG_DIR` is set.

## Latitude

None.

## Alternatives considered

- **Refuse a mount of the socket, as the superseded ADR did** — the user edits a file that VS Code
  reads too, and the Workspace then starts as it does without the mount.
- **Leave out a folder that holds the socket too** — the folder may be the whole home or `/run`. The
  Workspace would lose far more than the socket.
- **Give the socket on request** — the user could run the engine tests in a Workspace. Every process
  in it, an agent included, would control the host's containers (Q-1).
- **The host's folders or none, as before** — nothing to keep, but a repository gets the user's full
  access or asks for a login that is lost with its container.
- **The user sets `CLAUDE_CONFIG_DIR` and `GH_CONFIG_DIR` before `brood`** — it works today for one
  account at a time. A Definition that binds `~/.claude` is refused then, as two mounts meet.
- **Refuse a Definition that binds the login itself** — nothing of a Definition is replaced, but no
  profile works in a NUC project until its Definition changes.
- **An empty profile as the default** — the host's own folder is shared with nobody unasked. But
  each user signs in again after the update.
- **A second default for Git URLs** — fewer words at each start, but code nobody read gets an access
  without a question.
- **Tokens in a settings file, given as variables** — `claude setup-token` makes one for a year.
  Whoever asks the engine about the container reads it, and neither program renews it.
- **Only the credentials file shared, the settings apart** — a file replaced by a rename cannot
  replace a mount point, so a token refresh may not survive it.
- **Brood runs the login on the host** — it needs `claude` and `gh` there, which a host without them
  does not have. A Workspace holds the first, and `gh` where its image brings it.

## Sources / Prior art

- Claude Code, *Authentication*: a folder for each account, where a login lies, and
  `claude setup-token` — <https://code.claude.com/docs/en/authentication>, read on 2026-12-17.
- GitHub CLI, `gh help environment`: `GH_CONFIG_DIR`, `XDG_CONFIG_HOME` —
  <https://cli.github.com/manual/gh_help_environment>.
- [SEC-logins-chosen-by-profile](SEC-logins-chosen-by-profile.md), whose clauses stand here under
  their numbers, clause 6 changed.

## Consequences

- Positive: work and private accounts stay apart, and a repository can get a GitHub token with few
  rights.
- Positive: a Workspace of a profile sees neither the transcripts nor the settings of the host's own
  Claude Code.
- Positive: a NUC project started by its URL runs with a profile, where it was refused without
  `--share-logins`.
- Positive: a Definition that mounts the engine's socket for VS Code starts in Brood, without it.
- Negative / trade-offs: a program in such a Workspace that needs the engine fails. The phase
  `not-applied` says why.
- Negative / trade-offs: each process of a Workspace can read its profile and send it away. A
  profile limits the damage and does not prevent it.
- Negative / trade-offs: the Workspaces of one profile share its transcripts and settings, and one
  can change what the next one runs, such as a hook.
- Negative / trade-offs: what runs differs from what the Definition says where a mount is replaced.
  The phase `logins-replaced` and the label name it.
- Negative / trade-offs: a local folder's Workspace gets the host's own logins until the user sets
  another default.
- Negative / trade-offs: a new profile starts without the user's settings and plugins.
- Follow-ups: a broker that keeps the tokens on the host.

## Enforcement

Each test cites this ADR with a `Verifies:` marker. The tests of the superseded ADR stay for every
clause but 6, in `crates/brood-core/src/claude.rs`, `crates/brood-core/src/profiles.rs`,
`crates/brood-core/src/workspace.rs`, `crates/brood-api/tests/api.rs`,
`crates/brood-cli/tests/claude.rs`, and `crates/brood-cli/tests/settings.rs`. For clause 6, the unit
tests in `crates/brood-core/src/socket.rs` and `crates/brood-core/src/workspace.rs` check these, for
a local folder and for a Git URL:

- a mount of the socket is missing from what reaches the engine, and the phase names it;
- a symbolic link to the socket is left out the same way;
- a folder that holds the socket is refused, and so is such a `workspaceMount`;
- every other mount of the Definition stays.
