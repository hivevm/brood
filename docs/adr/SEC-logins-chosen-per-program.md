# SEC-logins-chosen-per-program: A new Workspace gets the logins of Claude Code and gh that the user chooses for each, in place of what its Definition mounts

- **Status:** ⚪ superseded by [SEC-logins-sourced-per-program](SEC-logins-sourced-per-program.md)
- **Date:** 2026-12-20
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code
- **Supersedes:** [SEC-logins-chosen-per-workspace](SEC-logins-chosen-per-workspace.md)

## Context

Claude Code runs in each Workspace (G-33), and agents there use `gh`. The host's own folders for both
are `~/.claude` and `~/.config/gh`. They hold the user's full access to Claude and GitHub, and the
settings and transcripts of every project beside it. G-30 asks that the user choose for each new
Workspace which logins it gets.

Forces:

- **A login is a file every process can read.** Whatever runs in a Workspace with a login, an agent
  included, can read it and send it away (*Threats & Forbidden Actions*).
- **One login does not fit every repository.** With the host's login, each repository gets the
  user's full access. With none, its user signs in again for each container. A pair of folders that
  Brood keeps apart, a profile, lies between the two.
- **A Definition can reach a login itself.** A NUC project binds `~/.claude` in its Definition.
  Where the user chose another login, that mount would bring the host's own.
- **A local folder is the user's own, and a clone is not.** A repository cloned from a Git URL is
  not trusted beyond its own Workspace. So a login may reach it only by an instruction of the user:
  an option at the start, or an entry of the list that
  [SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md) decides.
- **A mount cannot change later.** The engine sets the mounts of a container when it creates it.
- **One choice covers both logins until now.** A Workspace that needs `gh` alone gets the login of
  Claude Code too.
- **A Definition's own mount decides the place and the mode.** With the host's logins, Brood kept it
  until now, and refused one that met its own. Without logins, it refused the whole start. NUC
  projects bind `~/.claude`, so their users met that refusal often.

On 2026-12-20 the maintainer chose a switch for each program in the dialog *Start a Workspace*, and
beside them whose login it is. They chose that Brood replaces the Definition's mounts and warns.

## Decision

We will let the user choose the login of each program for a new Workspace, and put it in place of
what the Definition mounts.

1. **The host's folders.** The host's Claude Code configuration is the folder the host's
   `CLAUDE_CONFIG_DIR` names, otherwise `$HOME/.claude`. The host's `gh` configuration is the folder
   `GH_CONFIG_DIR` names, otherwise `$XDG_CONFIG_HOME/gh`, otherwise `$HOME/.config/gh`, as `gh`
   itself looks it up. A mount's source is compared with them after symbolic links are resolved,
   where the source exists.
2. **Choice.** The choice is `host`, `none`, or the name of a profile. Followed by `:claude` or
   `:gh`, as in `host:gh`, it gives the login of that program alone, and the other is withheld.
   Without either, it holds for both. `brood up --logins <choice>` and the API's `logins` make it
   for one Workspace. `--share-logins` and `shareLogins` stay and mean `host`. Without one of them,
   these hold:
   - A local folder's new Workspace gets the default of clause 7.
   - A Git URL's gets `none`, whatever the default is, unless a trusted source gives it a choice
     ([SEC-logins-given-by-trusted-sources §1](SEC-logins-given-by-trusted-sources.md)).
   - A clone in a host folder started again by its folder is a local folder.
3. **Given.** For each program whose login is given, these hold:
   - A folder that is no absolute path, or that nothing names, makes `brood up` refuse.
   - `brood up` must add a bind mount of the folder, writable. It lies at the target the
     definition's `containerEnv` gives in `CLAUDE_CONFIG_DIR` or `GH_CONFIG_DIR`. Without one, it
     lies where the Definition mounts the host's folder. Without that too, it lies at
     `/brood/claude` or `/brood/gh`, with the variable set to it in the container.
   - Brood must leave out a mount of the Definition whose source is the host's folder for that
     program. It must leave out one at the target of Brood's own mount too.
   - `brood up` must refuse before any call to the engine, naming the cause, where the two targets
     are one or one lies in the other. It must refuse a definition whose `remoteEnv` sets the
     variable of that program too: the processes Brood starts would look for the login elsewhere.
   - Before it creates or starts the container, `brood up` must create each missing host folder with
     the mode `0700`. The engine refuses a bind of a missing source.
4. **Withheld.** For each program whose login is withheld, Brood adds no mount and no variable, and
   creates no host folder. Where both are withheld, the phase `logins-withheld` says so.
   - Brood must leave out a mount of the Definition whose source is exactly the host's folder for
     that program.
   - `brood up` must refuse each other way to the login, before any call to the engine, naming the
     cause and `--logins`:
     - a mount from the host whose source lies in a login folder, or holds one. A mount from the
       host is a bind, or a volume whose source is an absolute path. Each folder of clause 1 counts,
       the one a variable names and the default beside it. So does the folder of the profiles
       (clause 6). Paths compare with `..` removed and the symbolic links of their deepest existing
       folder resolved;
     - such a mount whose source is no absolute path, since the engine's view of it is unknown;
     - such a mount where no login folder can be told, since neither its variable nor `HOME` is set;
     - a `${localEnv:...}` of a variable in which that program takes a login. For `gh`, these are
       `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, and `GITHUB_ENTERPRISE_TOKEN`. For Claude
       Code, these are `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, and `CLAUDE_CODE_OAUTH_TOKEN`.
5. **Kept.** A Workspace keeps the mounts its container was created with. A start of an existing
   container changes none, whatever it is asked. The label `brood.logins` on the container names the
   choice it was created with.
6. **Profiles.** A profile is the folder `brood/logins/<name>` under `$XDG_CONFIG_HOME`, else under
   `~/.config`. It holds the folders `claude` and `gh`, each with the mode `0700`. A name has 1 to
   32 characters out of `a-z`, `0-9`, and `-`, starts with a letter, and is neither `host` nor
   `none`. Brood must make a profile only where the user asks for it. A choice that names no profile
   must be refused by name.
7. **Default.** The setting `logins.default` names the default choice
   ([API-settings-name-trusted-urls](API-settings-name-trusted-urls.md)). Unset, it is `host`.
8. **Replaced and named.** The phase `logins-replaced` must name each mount of the Definition that
   Brood leaves out, with its source, its target, and what lies there now. The web UI must show that
   phase as a warning. Brood must not edit the `devcontainer.json`. With a profile, its folders are
   the ones that clause 3 mounts. Each refusal of clause 4 holds for what remains of the Definition.
9. **Signing in.** The user signs in inside a Workspace of the profile, with `claude` and
   `gh auth login`. The folders are writable, so that login serves each Workspace of the profile.
   Where a profile holds no login of one of the two, `brood up` must start the Workspace all the
   same. It must say so in the phase `logins-missing`.
10. **No secret passes through Brood.** Brood must not read, copy, print, or log the content of a
    login's file, nor send it through the API. It tests for the file alone.
    - A login's file is `.credentials.json` in Claude Code's folder and `hosts.yml` in that of `gh`.
    - The API's file endpoint must refuse such a file by name, by whatever link or path it is asked
      for. For that, the Brood Server must compare the file it opened with the login's files in the
      Workspace, by device and inode. It must do so before it sends a byte.
    - The endpoint must refuse a file in a Workspace with a login whose Brood Server cannot compare.
11. **Managed in both places.** `brood logins` lists, makes, and removes profiles. The API offers
    the same. At each start, the web UI must offer one switch for each program and, beside them,
    whose login it is. The switches must stand as the choice of clause 2 stands without an option:
    off for a Git URL that no trusted source matches. Brood must refuse to remove a profile that a
    Workspace's container names, running or not, or that a trusted source names.

**Out of scope:**

- a profile changed in an existing container;
- a login of one program from the host and of the other from a profile;
- a copy of a login's file that a process in the Workspace made;
- settings, plugins, or memory copied from the host into a profile, or between profiles;
- a default for all Git URLs, and a choice made by a `devcontainer.json`;
- tokens given as variables, and limits of a token's rights, which the user sets where it is made;
- a broker that keeps the tokens on the host and lends their use, and a firewall for a Workspace's
  network;
- a mount of other host folders by a Git URL's definition, such as `~/.ssh`, and a `${localEnv:...}`
  of other variables of the host, which another ADR decides;
- a login the host keeps in the macOS keychain or a keyring;
- `gh` as git's credential helper, and `~/.claude.json` where no `CLAUDE_CONFIG_DIR` is set.

## Latitude

None.

## Alternatives considered

- **Share with every Workspace, with no way to keep the logins out** — an earlier decision mounted
  the host's Claude Code and `gh` folders into every Workspace and forbade any Workspace without
  them, so one login served all. It did not stand: an agent in a repository nobody on the host read
  runs with the host's access to Claude and GitHub.
- **One choice for both programs, and the Definition's mounts kept** — an earlier decision. It did
  not stand: the maintainer wants each program by itself, and one rule for where a login comes from.
- **Refuse a Definition that mounts a withheld login** — the earlier rule too. Nothing of a
  Definition is replaced. But each NUC project cloned by its URL is refused until the user gives it
  the login, so the safe choice is the one that does not start.
- **Two options, one for each program** — the CLI reads well. The settings, the trusted sources, and
  the label would each need a second value. One word serves them all.
- **Refuse a login's file by its path** — no change of the Brood Server. A symbolic link in the
  Workspace gets around it.
- **Leave the mounts to the Definition, isolate on request** — a Definition without the mounts asks
  for a login in every Workspace.
- **The host's folders or none, and no profile** — an earlier decision. Nothing is to keep, but a
  repository gets the user's full access or asks for a login that is lost with its container.
- **The user sets `CLAUDE_CONFIG_DIR` and `GH_CONFIG_DIR` before `brood`** — it works today for one
  account at a time. A Definition that binds `~/.claude` is refused then, as two mounts meet.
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
- **A broker on the host that lends the use of a token** — the token never enters the Workspace. It
  needs a proxy for Claude Code and a credential helper for git, and whether a subscription's login
  works through a proxy is not known.
- **A firewall in each Workspace** — limits where a token can go, but needs `NET_ADMIN` and a list
  of hosts to keep.
- **Pass tokens as variables, or copy them** — a copy outlives its revocation on the host, and a
  login in one Workspace would not reach the others.

## Sources / Prior art

- Claude Code, *Authentication*: a folder for each account, where a login lies, and `claude
  setup-token` — <https://code.claude.com/docs/en/authentication>, read on 2026-12-17.
- GitHub CLI, `gh help environment`: `GH_CONFIG_DIR`, `XDG_CONFIG_HOME`, and the variables of a
  token — <https://cli.github.com/manual/gh_help_environment>.
- The XDG Base Directory Specification, `$XDG_CONFIG_HOME` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.

## Consequences

- Positive: work and private accounts stay apart, and a repository can get a GitHub token with few
  rights.
- Positive: a Workspace of a profile sees neither the transcripts nor the settings of the host's own
  Claude Code.
- Negative / trade-offs: each process of a Workspace can read its profile and send it away. A
  profile limits the damage and does not prevent it.
- Negative / trade-offs: the Workspaces of one profile share its transcripts and settings, and one
  can change what the next one runs, such as a hook.
- Positive: a repository that needs `gh` alone gets no login of Claude Code.
- Positive: a Git URL whose Definition binds a login starts without it, where it was refused.
- Negative / trade-offs: what runs differs from what the Definition says where a mount is replaced.
  The phase `logins-replaced` and the label name it. A mount the Definition makes read-only becomes
  writable where the login is given.
- Negative / trade-offs: a Workspace with a login and a Brood Server of an older version shows no
  file in the UI until it starts again.
- Negative / trade-offs: a local folder's Workspace gets the host's own logins until the user sets
  another default.
- Negative / trade-offs: a new profile starts without the user's settings and plugins.
- Follow-ups: a broker that keeps the tokens on the host.

## Enforcement

Each test cites this ADR with a `Verifies:` marker. They lie in `crates/brood-core/src/claude.rs`,
`crates/brood-core/src/profiles.rs`, `crates/brood-core/src/workspace.rs`,
`crates/brood-api/tests/api.rs`, `crates/brood-cli/tests/claude.rs`, and
`crates/brood-cli/tests/settings.rs`, and check these:

- a local folder's Workspace gets the default, and a Git URL's gets none without a choice;
- each choice gives the logins of the programs it names, and withholds the other;
- a mount of the Definition is left out and named, for a login given and for one withheld;
- each conflict of clause 3 is refused;
- each other way of clause 4 to a withheld login is refused before any call to the engine;
- a profile takes the place of the host's folders, and is made for its user alone;
- the file endpoint refuses a login's file by its path, by a symbolic link, and by a hard link;
- an existing container keeps its logins, and a profile in use is not removed.
