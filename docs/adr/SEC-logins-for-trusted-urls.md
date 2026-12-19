# SEC-logins-for-trusted-urls: A Workspace gets the logins the user chose, for a Git URL at its start or by a list of trusted sources

- **Status:** 🟡 proposed
- **Date:** 2026-12-19
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code
- **Supersedes:** [SEC-engine-socket-left-out](SEC-engine-socket-left-out.md)

## Context

Claude Code runs in each Workspace (G-8), and agents there use `gh`. The host's own folders for both
are `~/.claude` and `~/.config/gh`. They hold the user's full access to Claude and GitHub, and the
settings and transcripts of every project beside it. The superseded ADR lets the user choose `host`,
a profile, or `none` for each Workspace. It gives a Git URL's Workspace (G-4) `none` unless the
request names a choice, and it puts a list of trusted URLs out of scope.

A NUC project binds `~/.claude` in its Definition. Started by its Git URL, it is refused until the
user repeats the start with `--logins host`. On 2026-12-18 and 2026-12-19 this met the maintainer
with two repositories of their own, once in the volume and once with `--into`. A question that
returns for each of one's own repositories is answered without reading. It then protects nothing
where it matters, at a repository nobody has read.

The credentials are an asset, and a repository cloned from a Git URL is not trusted beyond its own
Workspace (*Threats & Forbidden Actions*). So a login may reach it only by an instruction of the
user. A default for all URLs is none: it holds for code nobody chose. An entry that names the
repository or its owner is one.

On 2026-12-19 the maintainer chose four things:

- an entry names one repository or all repositories of an owner;
- each entry names its own choice of logins;
- the trust covers logins alone, and no other protection of a Git URL;
- the CLI and the web UI both change the list.

All other clauses of the superseded ADR stand here unchanged, under their numbers. Clauses 2, 8,
and 12 change, and clauses 13 to 16 are new.

A list of trusted URLs needs a clone that is what it says. Brood reuses a clone whose `origin` is
the URL ([ARC-git-urls-cloned-by-helper §3](ARC-git-urls-cloned-by-helper.md)). An agent in a
Workspace can rewrite its own clone's `origin`. A Definition can also mount the whole volume
`dc-projects` today, and with it every other clone. Either way a repository nobody trusts could pass
as a trusted one. On 2026-12-19 the maintainer asked to close this gap in the same decision.

## Decision

We will let the user choose each new Workspace's logins, at its start or by a list of trusted Git
sources, without the engine's socket.

1. **The host's folders.** The host's Claude Code configuration is the folder the host's
   `CLAUDE_CONFIG_DIR` names, otherwise `$HOME/.claude`. The host's `gh` configuration is the
   folder `GH_CONFIG_DIR` names, otherwise `$XDG_CONFIG_HOME/gh`, otherwise `$HOME/.config/gh`, as
   `gh` itself looks it up. A mount's source is compared with them after symbolic links are
   resolved, where the source exists.
2. **Choice.** The choice is `host`, `none`, or the name of a profile. `brood up --logins <choice>`
   and the API's `logins` make it for one Workspace. `--share-logins` and `shareLogins` stay and
   mean `host`. Without one of them, these hold:
   - A local folder's new Workspace gets the default of clause 8.
   - A Git URL's gets the choice of the trusted source that matches it (clause 13), cloned into the
     volume or by `--into`. Where none matches, it gets `none`, whatever the default is.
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
   ([API-settings-name-trusted-urls](API-settings-name-trusted-urls.md)). Unset, it is `host`.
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
    Workspace's container names, running or not, or that a trusted source names.
13. **Trusted sources.** The setting `logins.trusted` maps each trusted source to a choice of
    clause 2. Without an entry, no Git URL is trusted.
    - An entry is `<host>/<path>`, such as `github.com/hivevm/brood`, or `<host>/<path>/*`, such as
      `github.com/hivevm/*`. The path has at least one segment, so no entry covers a whole host.
    - `*` stands for exactly one last segment. Brood must refuse an entry with a `*` elsewhere.
    - Brood must match the URL the user gave, and nothing the repository says. It compares the host
      without regard to case, and the path exactly, without a trailing `/` or `.git`.
    - Only a URL of `https`, of `ssh`, or of the form `user@host:path` can match. One with a port, a
      query, a fragment, a `%`, or an empty, `.`, or `..` segment must match no entry. Neither must
      one whose user or password holds more than letters, digits, `.`, `_`, `~`, and `-`.
    - Where two entries match, the one without `*` wins. An entry may name `none`, which takes one
      repository out of its owner's entry.
14. **Logins alone.** A match gives the choice of logins and nothing else. The source stays a Git
    URL for every other rule, such as those for `initializeCommand`, the host's ports, its display,
    and the files Brood reads.
15. **Named and confirmed.** Where a match gives a new container its logins, `brood up` and the
    API's start must name the entry and its choice in the phase `logins-trusted`. The web UI must
    ask before it adds an entry that gives a login. It must ask too before a removal leaves a source
    to an entry that covers it. `brood logins trust <source> <choice>` adds an entry, and
    `brood logins untrust <source>` removes it. A removed entry changes no container that exists
    (clause 5).
16. **A clone Brood knows.** The logins of a trusted source go only to a clone that Brood made from
    that URL, and that no Workspace of another URL reaches:
    - With each new clone of a Git URL, Brood must write a random mark of 128 bits into the clone's
      `.git/config`. Before a Workspace mounts the clone, Brood must record the mark with the URL in
      the file `clones.json`. It lies beside the settings, with the mode `0600`.
    - Where Brood cannot write the record, it makes the clone all the same, without a mark.
    - The record must not hold a password that stands in the URL.
    - A reused clone gets the choice of a trusted source only where its mark is recorded for its
      folder and for that URL. Another form of the URL counts as the same one where clause 13 reads
      the same host and path in both. Otherwise the clone gets `none`, and the phase
      `logins-withheld` must say why and name `--logins`. Brood must follow no symbolic link to the
      clone's `.git/config`.
    - Brood must refuse a clone whose mark is recorded for another URL, whatever the choice.
    - Brood must create no container from a Git URL's Definition that mounts the volume
      `dc-projects` without the subpath of its own clone, whatever the choice. A Feature's mount
      counts too.
    - Where the choice is not `host`, Brood must also refuse a host path that reaches the folder of
      that volume or of another recorded clone. The same holds for the folder around its own clone
      and for the one `start.cloneInto` names. With the host's logins, a Workspace may mount the
      whole home, which holds `clones.json` itself.
    - Clause 4 keeps `clones.json` from a Workspace as it keeps the settings.

**Out of scope:**

- a profile changed in an existing container;
- settings, plugins, or memory copied from the host into a profile, or between profiles;
- a default for all Git URLs, and a choice made by a `devcontainer.json`;
- trust in a branch, a commit, or a signature, and a check of who wrote what a repository holds;
- trust that covers the host's commands, ports, or display;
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

- **Keep the question at each start** — nothing to build, since the web UI offers the host's logins
  after the refusal. But the user confirms it for each repository of their own until they no longer
  read it.
- **Remember the consent for one repository** — nobody writes a pattern, and nothing new is trusted
  unseen. An owner with many repositories answers once for each. An entry without `*` does the same.
- **Single repositories alone, without `*`** — the narrowest list, with one entry for each
  repository.
- **A trusted source counts as a local folder** — one rule for both, but its `initializeCommand`
  would run on the host unasked, as the user.
- **A trusted source gets `logins.default`** — no choice for each entry, so work and private
  repositories would share one login.
- **Trust the clone's `origin`** — nothing to record, but an agent in a Workspace writes the
  `.git/config` of its clone.
- **Record the clone's place in place of a mark** — no mark in the clone. But Docker and Podman each
  have a volume `dc-projects`, and a place in one would pass for the same place in the other.
- **Clone anew at each start of a trusted URL** — no record at all, but work not pushed is lost.
- **Refuse a mount of the socket, as an earlier ADR did** — the user edits a file that VS Code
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

- Visual Studio Code, *Workspace Trust*: a trusted parent folder covers its subfolders —
  <https://code.visualstudio.com/docs/editing/workspaces/workspace-trust>, read on 2026-12-19.
- Git, `safe.directory`: a list of the user's alone, which a repository cannot change, where a
  trailing `/*` covers the repositories below — <https://git-scm.com/docs/git-config>, read on
  2026-12-19.
- GitHub Codespaces, *GPG verification*: a selected list of trusted repositories is recommended over
  all —
  <https://docs.github.com/en/codespaces/managing-your-codespaces/managing-gpg-verification-for-github-codespaces>,
  read on 2026-12-19.
- Claude Code, *Authentication*, and GitHub CLI, `gh help environment`, as the superseded ADR cites
  them: the folders and variables of a login.
- [SEC-engine-socket-left-out](SEC-engine-socket-left-out.md), whose clauses stand here under their
  numbers, clauses 2, 8, and 12 changed.

## Consequences

- Positive: work and private accounts stay apart, and a repository can get a GitHub token with few
  rights.
- Positive: a Workspace of a profile sees neither the transcripts nor the settings of the host's own
  Claude Code.
- Positive: a NUC project of a trusted owner starts by its URL without a further option.
- Positive: the question that remains is for a source the user has not named, where it matters.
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
- Negative / trade-offs: an entry with `*` trusts repositories that do not exist yet. Whoever may
  create one under that owner, or push to one, can write a Definition that reaches the login.
- Negative / trade-offs: the user confirms once and reads no later change of the Definition.
- Positive: a clone with a forged `origin` is refused for `--logins host` too, while it keeps its
  mark. Without a mark it passes there as before, since older clones have none.
- Negative / trade-offs: a clone made before this decision has no mark. It starts without a login
  once more, until the user names `--logins` or Brood clones it anew.
- Negative / trade-offs: a Git URL's Definition that mounts the whole volume, as one written for VS
  Code may, no longer starts. A container made before keeps its mounts until it is removed.
- Negative / trade-offs: an agent in a trusted repository's own Workspace can change its Definition.
  The next new container of that clone then starts by the changed one.
- Negative / trade-offs: a Git URL's Definition may still bind other folders of the host, as before.
  One that binds an engine's own files can reach any clone. One that binds a folder first named by
  `--into` later can reach the clones made there.
- Negative / trade-offs: a bind from within a clone on the host is resolved by the engine at each
  start of the container. An agent can put a symbolic link there meanwhile, as before.
- Negative / trade-offs: an entry names no user of an `ssh` URL. On a host where a path lies in the
  user's home, the same entry covers each user's repository.
- Follow-ups: a broker that keeps the tokens on the host; a check of a container's binds before it
  starts again; which other host folders a Git URL's
  Definition may bind.

## Enforcement

Each test cites this ADR with a `Verifies:` marker. The tests of the superseded ADR stay for every
clause they check, in `crates/brood-core/src/claude.rs`, `crates/brood-core/src/profiles.rs`,
`crates/brood-core/src/socket.rs`, `crates/brood-core/src/workspace.rs`,
`crates/brood-api/tests/api.rs`, `crates/brood-cli/tests/claude.rs`, and
`crates/brood-cli/tests/settings.rs`. New tests check these:

- a table of URLs and entries in `crates/brood-core/` holds each form that matches;
- the same table holds those that must not match: `https://github.com@evil.example/hivevm/x`,
  `https://github.com.evil.example/hivevm/x`, a port, a `..`, and a path one level below the `*`;
- the entry without `*` wins, and `none` takes a repository out;
- a trusted URL starts with the logins of its entry, in the volume and with `--into`, and an option
  of the call wins over the entry;
- a trusted URL still runs no `initializeCommand`, and reaches no port and no display of the host;
- the phase `logins-trusted` names the entry, and an existing container keeps its logins;
- a profile that an entry names is not removed;
- a reused clone gets the trusted logins with its recorded mark, and none without it;
- a clone with a forged `origin`, whose mark is recorded for another URL, is refused;
- a Git URL's Definition that mounts the whole volume, another clone's subpath, or the folder of
  another clone on the host is refused;
- the web UI's script asks before it adds an entry.
