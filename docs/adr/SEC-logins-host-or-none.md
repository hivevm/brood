# SEC-logins-host-or-none: Each program's login in a new Workspace is the host's or none, chosen by the call, the settings, a GitHub remote, or a trusted source

- **Status:** 🟢 accepted
- **Date:** 2026-12-24
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, `crates/brood-server/`, `crates/brood-client/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code
- **Supersedes:** [SEC-logins-given-from-host](SEC-logins-given-from-host.md)

## Context

[SEC-logins-given-from-host](SEC-logins-given-from-host.md), accepted on 2026-12-22, gives each
program's login in a new Workspace from the host or not at all. Release 0.9.1 changed two of its
checks. On 2026-12-23 the maintainer chose both fixes, and pull request #121 merged them:

- **A mount that reaches a login is the home's rule's.** The check of such a mount for a login
  withheld, `refuse_ways` in `crates/brood-core/src/claude.rs`, is gone. The home's rule runs
  before the logins, and it refused first every mount that check would refuse, whatever the
  choice ([SEC-home-reached-by-named-folders](SEC-home-reached-by-named-folders.md)). Its refusal
  names no `--logins`, and the API's carries no field `logins`.
- **The clones are checked whatever the logins.** A Git URL's mount of a host path that reaches
  other clones passed under the choice `host`, since that choice gave the whole home. No Workspace
  mounts the home now, so that reason went. A folder of clones outside the home, such as one
  `start.cloneInto` names, passed under `host`.

The old ADR's clause 4 still names the mounts and the field `logins` for them, and its clause 17
still reads "Where the choice is not `host`". This ADR states the decision whole, as the code does
it now. Every clause keeps its number. Clause 4 refuses a variable of a login, and leaves a mount
to the home's rule. Clause 17 checks the clones whatever the choice. Clauses 1, 6, and 17 say how
paths compare, and what keeps the folder `brood` from a Workspace, without clause 4's mounts.
Nothing else of the decision changes. What follows is the context of the old ADR.

[SEC-logins-one-source-per-program](SEC-logins-one-source-per-program.md), accepted on
2026-12-22, gives each program's login from one source: the host, a profile, or none. On the
same day the maintainer changed four points of it:

- **The profiles go, for both programs.** A Workspace gets the host's login of Claude Code and of
  `gh`, or none of it. A profile had to be signed into anew, and no second account is wanted.
- **`gh` follows the project.** A project with a remote on GitHub gets the login of `gh` by default.
  One without such a remote gets none by default. The user may turn it on, in the settings or at
  the start.
- **The settings of each program stand apart.** Claude Code's login and that of `gh` are two keys.
  The settings of git are a third topic, which
  [SEC-git-config-in-a-volume](SEC-git-config-in-a-volume.md) decides apart from GitHub.
- **The start form offers `gh`'s login.** It is a switch now, no choice of an account. So the
  reason the start form lost its logins on 2026-12-20, an account where the user thinks of tools,
  no longer holds for `gh`.

[SEC-logins-given-from-host](SEC-logins-given-from-host.md) stated that decision whole. Clauses 1
to 17 kept their numbers, also where their text changed. Clause 18 was new. *Consequences* gives
the map of each clause that changed then.

Forces:

- **Claude Code and `gh` run in each Workspace** (G-33, G-30). The host's own folders for both are
  `~/.claude` and `~/.config/gh`. They hold the user's full access to Claude and GitHub, and the
  settings and transcripts of every project beside it.
- **A login is a file every process can read.** Whatever runs in a Workspace with a login, an agent
  included, can read it and send it away (*Threats & Forbidden Actions*).
- **A login is renewed.** Claude Code refreshes its token every few hours. `gh auth login`,
  `refresh`, `switch`, and `logout` write `hosts.yml` in place, by truncating and rewriting the same
  file. So a bind of that file alone shows each renewal in every Workspace, and on the host.
- **`config.yml` of `gh` runs programs.** An alias with `!` is a shell command, and `editor`,
  `pager`, `browser`, and `http_unix_socket` name programs or a socket. Shared, one Workspace would
  set what the host and the others run.
- **A renewal may start inside a Workspace.** The user signs in again where they work. A read-only
  login would make them leave the Workspace for the host.
- **`gh` is of no use to a project that is not on GitHub,** and its login then only widens what an
  agent there can reach. A project on GitHub needs it to open a pull request.
- **A Definition can reach a login itself.** NUC projects bind `~/.claude` in their Definition.
  Where Brood refused such a mount, their users met the refusal often.
- **A local folder is the user's own, and a clone is not.** A repository cloned from a Git URL is
  not trusted beyond its own Workspace. So a login may reach it only by an instruction of the user.
- **A question asked at each start of one's own repositories is answered without reading.** On
  2026-12-18 and 2026-12-19 this met the maintainer with two repositories of their own. The
  question then protects nothing where it matters, at a repository nobody has read.
- **A list of trusted URLs needs a clone that is what it says.** Brood reuses a clone whose
  `origin` is the URL ([ARC-git-urls-cloned-by-helper §3](ARC-git-urls-cloned-by-helper.md)). An
  agent in a Workspace can rewrite its own clone's `origin`. A Definition that mounts the whole
  volume `dc-projects` reaches every clone.
- **A mount cannot change later.** The engine sets the mounts of a container when it creates it.
- **Older records name profiles.** A label `brood.logins`, the setting `logins.default`, and a
  trusted entry may name a profile that an older Brood made. Read as the host's login, such a name
  would widen what a Workspace gets. The maintainer decided on 2026-12-22 that the containers and
  settings of an older Brood need not work on: Brood refuses them, and a rebuild or a new value
  makes them anew.
- **Claude Code's data grows.** Its transcripts and caches of every project lie in one folder
  beside the login. The proposed
  [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) is to keep them apart
  for each Workspace. It binds them over the host's folder, which stays the base, so that the
  login and its lock stay one.
- **Another ADR refuses more mounts.**
  [SEC-home-reached-by-named-folders](SEC-home-reached-by-named-folders.md) refuses each mount of a
  Definition into the home but named folders, whatever the logins. It refuses each mount that
  meets a login's folder too, wherever it lies. So clause 4 refuses no mount itself.

The maintainer decided these points on 2026-12-19, 2026-12-20, and 2026-12-22:

- The settings hold Claude Code and GitHub apart, each with its login, and git apart from both.
- A Workspace gets each program's login from the host, or none.
- The login of `gh` is a writable bind of the host's `hosts.yml` alone, so that a renewal reaches
  each place, and each Workspace keeps its own `config.yml`.
- The start form offers the switch of `gh` for a local folder and for a trusted Git URL.
- A container whose label names a profile may be rebuilt with a choice of the call.
- A local folder's default for `gh` follows its remote on GitHub, and the user may change it.
- A trusted entry names one repository or all repositories of an owner, each with its own choice.
- The trust covers logins alone, and the CLI and the web UI both change the list.
- In the web UI, a Git URL gets a login by the list of trusted sources alone.

## Decision

We will give each program's login in a new Workspace from the host or not at all. The call
chooses, else the settings or a trusted source. That login takes the place of what the Definition
mounts.

1. **The host's folders.** The host's Claude Code configuration is the folder the host's
   `CLAUDE_CONFIG_DIR` names, otherwise `$HOME/.claude`. The host's `gh` configuration is the folder
   `GH_CONFIG_DIR` names, otherwise `$XDG_CONFIG_HOME/gh`, otherwise `$HOME/.config/gh`, as `gh`
   itself looks it up. A mount's source is compared with them with `..` removed and every symbolic
   link resolved, the source's own included, as far as the path exists.
2. **Choice.** A choice names, for each program, whether a Workspace gets the host's login. It is
   written in one grammar, wherever it stands: an option, the API, a trusted entry, and the label of
   clause 5.
   - `host` gives the host's login of both programs. `none` gives neither.
   - `host:claude` or `host:gh` gives that program's login alone. The other login is withheld.
   - Brood must accept `host:claude,host:gh`, two such words with a comma between them.
   - Brood must refuse a choice that names a program twice, and `none` with a program.
   - Brood must refuse every other word, such as the name of a profile.
   - That refusal must say that Brood keeps no profiles, and name `host` and `none`.
   - Brood must write a choice in its shortest form: `host:claude,host:gh` becomes `host`.

   Who chooses for a new Workspace:
   - The call chooses first. `brood up --logins <choice>`, `brood rebuild --logins <choice>`, and
     the API's `logins` of a start or a rebuild make it for that Workspace alone.
   - `--share-logins` and `shareLogins` stay and mean `host`.
   - Without a choice of the call, a local folder's new Workspace gets the default of clause 7.
   - A Git URL's gets `none`, whatever the default is, unless a trusted source gives it a choice
     (clause 14).
   - A clone in a host folder started again by its folder is a local folder.
   - A rebuild without a choice keeps the choice of the old container.
3. **Given.** For each program whose login is given, these hold:
   - A host folder of clause 1 that is no absolute path, or that nothing names, makes `brood up`
     refuse.
   - For Claude Code, `brood up` must add a bind mount of the host's folder, writable.
   - For `gh`, `brood up` must add a bind mount of the host's `hosts.yml` alone, writable. It must
     bind neither the folder of `gh` nor its `config.yml`.
   - The target of Claude Code's mount, and the folder of `gh`'s target, is the one the
     definition's `containerEnv` gives in `CLAUDE_CONFIG_DIR` or `GH_CONFIG_DIR`.
   - Without one, it is where the Definition mounts the host's folder.
   - Without that too, it is `/brood/claude` or `/brood/gh`, with the variable set to it in the
     container.
   - `gh`'s mount lies at `hosts.yml` in that folder.
   - The engine makes that folder, and each missing folder above it. Before any process of the user
     runs, Brood must give each of them to the Workspace's remote user.
   - It must not change the owner of `hosts.yml`.
   - Brood must leave out a mount of the Definition whose source is the host's folder for that
     program. It must leave out one at the target of Brood's own mount too.
   - `brood up` must refuse before any call to the engine, naming the cause, where the two targets
     are one or one lies in the other. It must refuse a definition whose `remoteEnv` sets the
     variable of that program too: the processes Brood starts would look for the login elsewhere.
   - Before it creates or starts the container, `brood up` must create each missing host folder with
     the mode `0700`. The engine refuses a bind of a missing source.
   - Where the host has no `hosts.yml`, `brood up` must create it first, empty, with the mode
     `0600`.
   - For Claude Code, the host's folder is the base of the Workspace's configuration.
   - [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) decides what Brood
     binds over that base. Those are the Workspace's own folders and the user's settings, read-only.
4. **Withheld.** For each program whose login is withheld, Brood adds no mount and no variable, and
   creates no host folder. Where both are withheld, the phase `logins-withheld` says so.
   - Claude Code is the one exception. Its Workspace gets a data folder of its own as
     `CLAUDE_CONFIG_DIR`, as
     [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) decides.
   - That folder holds no login of the host, and no settings of the user.
   - Brood must leave out a mount of the Definition whose source is exactly a host folder of clause
     1 for that program. That is the one a variable names, or a default beside it.
   - `brood up` must refuse a `${localEnv:...}` of a variable in which that program takes a login.
     It must refuse before any call to the engine, naming the cause and `--logins`.
     - For `gh`, these are `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, and
       `GITHUB_ENTERPRISE_TOKEN`.
     - For Claude Code, these are `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, and
       `CLAUDE_CODE_OAUTH_TOKEN`.
   - These refusals must hold whatever another ADR refuses beside them.
   - The API's refusal must name each such program, `claude` or `gh`, in its field `logins`. A
     client tells this refusal by that field.
   - The home's rule refuses each other way to the login by a mount, whatever the choice
     ([SEC-home-reached-by-named-folders §1](SEC-home-reached-by-named-folders.md) to
     [SEC-home-reached-by-named-folders §4](SEC-home-reached-by-named-folders.md)).
   - That refusal names no `--logins`, and the API's carries no field `logins`
     ([SEC-home-reached-by-named-folders §8](SEC-home-reached-by-named-folders.md)).
5. **Kept.** A Workspace keeps the mounts its container was created with. A start of an existing
   container changes none, whatever it is asked. The label `brood.logins` on the container names the
   choice it was created with. A changed setting or trusted entry changes no container that exists.
   - Where the call asks an existing container for another choice, `brood up` must name it in the
     phase `not-applied`, with how to start anew.
   - So must it where a trusted entry gives a choice to an existing container without logins.
   - Brood may find a label of an existing container that is no choice of clause 2. A label that
     names a profile of an older Brood is one. Then Brood must refuse a start of that container from
     any source, and a rebuild whose call names no choice.
   - That refusal names the label, its text, and the Workspace. It names
     `brood rebuild <name> --logins <choice>`, and says that `brood rm <name>` removes the
     container.
   - Brood must allow a rebuild of such a container whose call names a choice. The new container
     gets that choice, and the label names it.
   - [SEC-home-reached-by-named-folders](SEC-home-reached-by-named-folders.md) refuses a start of a
     container that mounts into the home, until it is rebuilt. That refusal holds beside this
     clause.
   - Brood must refuse a start of a container created with the mount of an older Brood, until it is
     rebuilt. That mount binds the host's whole folder of `gh`, or of Claude Code.
   - Brood tells such a mount by its source, on a container without the label `brood.claudeData` of
     [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md).
   - This refusal works as
     [SEC-home-reached-by-named-folders §5](SEC-home-reached-by-named-folders.md) says. It holds in
     place of this clause, for these mounts alone.
6. **No profiles.** Brood keeps no profile of logins.
   - Brood must not make, list, choose, or mount a profile.
   - Brood must not read, change, or remove the folder `brood/logins` of the host user's
     configuration, where an older Brood kept its profiles.
   - The home's rule keeps it from every Workspace, as part of the folder `brood`
     ([SEC-home-reached-by-named-folders §4](SEC-home-reached-by-named-folders.md)).
7. **Default.** Two settings give a local folder's new Workspace its default, one for each
   program:
   - `logins.claude` is `on` or `off`. Unset, it is `on`.
   - `logins.gh` is `auto`, `on`, or `off`. Unset, it is `auto`.
   - With `auto`, the Workspace gets the host's login of `gh` where clause 18 finds a GitHub remote.
     Otherwise it gets none.
   - The settings file is the one of
     [API-settings-file-with-program-keys](API-settings-file-with-program-keys.md), which lists both
     keys.
   - A `logins.default` of an older Brood is a key Brood does not know, as
     [API-settings-file-with-program-keys §6](API-settings-file-with-program-keys.md) says. Brood
     reads nothing of it.
8. **Replaced and named.** The phase `logins-replaced` must name each mount of the Definition that
   Brood leaves out, with its source, its target, and what lies there now. The web UI must show that
   phase as a warning. Brood must not edit the `devcontainer.json`. Each refusal of clause 4 holds
   for what remains of the Definition.
9. **Signing in.** The user signs in on the host, or inside a Workspace that has the host's login.
   - The user signs in with `claude`, and with `gh auth login`.
   - The login is writable. So a sign-in or a renewal in one place reaches the host and each
     Workspace with that login.
   - `gh` writes `hosts.yml` in place, so the file keeps its inode. A switch or a logout reaches
     each place too.
   - The first `gh auth login` in a Workspace writes that Workspace's own `config.yml`.
   - Where the host holds no login of a program that a Workspace gets, `brood up` must start the
     Workspace all the same. It must say so in the phase `logins-missing`.
10. **No secret passes through Brood.** Brood must not read, copy, print, or log the content of a
    login's file, nor send it through the API. It tests for the file alone.
    - A login's file is `.credentials.json` in Claude Code's folder and `hosts.yml` in that of `gh`.
    - The API's file endpoint must refuse such a file by name, by whatever link or path it is asked
      for. For that, the Brood Server must compare the file it opened with the login's files in the
      Workspace, by device and inode. It must do so before it sends a byte.
    - The endpoint must refuse a file in a Workspace with a login whose Brood Server cannot compare.
11. **Managed in both places.** `brood logins trust` and `brood logins untrust` change the trusted
    sources (clause 16). The API offers the same.
    - Brood must offer no command and no endpoint that makes, lists, or removes a profile.
12. **In the web UI.** The settings must offer the login of each program apart.
    - The section of Claude Code must offer `logins.claude`. The section of GitHub must offer
      `logins.gh`.
      [API-settings-file-with-program-keys](API-settings-file-with-program-keys.md) lists both keys.
    - Each change must leave the other key as it is.
    - The section of GitHub must hold no setting of git.
    - For a local folder, the start form must offer one switch for the login of `gh`. Its preset is
      what clause 7 gives.
    - The start form must say why: the GitHub remote it found, or that it found none.
    - For a Git URL that a trusted entry matches, the start form must offer that switch too. Its
      preset is what the entry gives.
    - For a Git URL that no trusted entry matches, the start form must offer no switch. The web UI
      must name no login for it.
    - Where the user turns that switch, the web UI must name the whole choice in the start.
    - The start form must offer no other choice of logins. It must show which login each program
      gets, and the trusted source that gives it, or that a Git URL is no trusted source.
    - It must lead to the settings.
    - Where the switch stays as it is, the web UI must name no choice for a new Workspace, so that
      clause 2 decides.
    - Where it starts a Workspace again, it names the choice of the old container. A rebuild names
      none, and clause 2 keeps it.
    - Where Brood refuses a Definition for a withheld login, the web UI must lead to the settings.
      For a Git URL, it leads to the trusted sources, else to the section of the program. It must
      not offer to start with the host's logins.
    - Where the web UI adds a trusted entry, its preset must give `gh` where the entry's host is
      `github.com`. Otherwise it must withhold `gh`.
13. **Apart from the installation.** Whether Brood installs a program must not change whether the
    Workspace gets its login. A login withheld must not keep Brood from installing the program.
14. **Trusted sources.** The setting `logins.trusted` maps each trusted source to a choice of clause
    2. Without an entry, no Git URL is trusted. A Git URL's new Workspace gets the choice of the
    entry that matches it, cloned into the volume or by `--into`, as clause 17 allows.
    - An entry is `<host>/<path>`, such as `github.com/hivevm/brood`, or `<host>/<path>/*`, such as
      `github.com/hivevm/*`. The path has at least one segment, so no entry covers a whole host.
    - `*` stands for exactly one last segment. Brood must refuse an entry with a `*` elsewhere.
    - Brood must refuse an entry whose host holds more than letters, digits, `.`, and `-`. It must
      refuse one with a segment that is empty, `.`, or `..`, and one with a segment that
      holds a space, a control character, `%`, `?`, `#`, `@`, `:`, or `\`.
    - Brood must refuse two entries that cover the same source.
    - Brood must refuse to write an entry whose choice is no choice of clause 2.
    - An entry whose choice is no choice of clause 2 is a value not allowed, as
      [API-settings-file-with-program-keys §6](API-settings-file-with-program-keys.md) says. An
      entry of an older Brood that names a profile is one.
    - Brood must match the URL the user gave, and nothing the repository says. It compares the host
      without regard to case, and the path exactly, without a trailing `/` or `.git`.
    - Only a URL of `https`, of `ssh`, or of the form `user@host:path` can match. One with a port, a
      query, a fragment, a `%`, or an empty, `.`, or `..` segment must match no entry. Neither must
      one whose user or password holds more than letters, digits, `.`, `_`, `~`, and `-`.
    - Where two entries match, the one without `*` wins. An entry may name `none`, which takes one
      repository out of its owner's entry.
15. **Logins alone.** A match gives the choice of logins and nothing else. The source stays a Git
    URL for every other rule, such as those for `initializeCommand`, the host's ports, its display,
    and the files Brood reads.
16. **Named and confirmed.** Where a match gives a new container a login, `brood up` and the API's
    start must name the entry and its choice in the phase `logins-trusted`.
    - The web UI must ask before it adds an entry that gives a login. It must ask too before a
      removal leaves a source to an entry that covers it.
    - `brood logins trust <source> <choice>` adds an entry, or replaces the one that covers the
      same source. `brood logins untrust <source>` removes it.
17. **A clone Brood knows.** The choice of a trusted source goes only to a clone that Brood made
    from that URL, and that no Workspace of another URL reaches:
    - With each new clone of a Git URL, Brood must write a random mark of 128 bits into the clone's
      `.git/config`. Before a Workspace mounts the clone, Brood must record the mark with the URL in
      the file `clones.json`. It lies beside the settings, with the mode `0600`.
    - Where Brood cannot write the record, it makes the clone all the same, without a mark.
    - The record must not hold a password that stands in the URL.
    - A reused clone gets the choice of a trusted source only where its mark is recorded for its
      folder and for that URL. Another form of the URL counts as the same one where clause 14 reads
      the same host and path in both.
    - Otherwise the clone gets `none`, and the phase `logins-withheld` must say why and name
      `--logins`. Brood must follow no symbolic link to the clone's `.git/config`.
    - Brood must refuse a clone whose mark is recorded for another URL, whatever the choice.
    - Brood must create no container from a Git URL's Definition that mounts the volume
      `dc-projects` without the subpath of its own clone, whatever the choice. A Feature's
      mount counts too.
    - Whatever the choice, Brood must also refuse a host path that reaches the folder of that volume
      or of another recorded clone. The same holds for the folder around its own clone and for the
      one `start.cloneInto` names.
    - No Workspace mounts the home under any choice
      ([SEC-home-reached-by-named-folders §1](SEC-home-reached-by-named-folders.md)).
    - The home's rule keeps `clones.json` from a Workspace, as it lies in the folder `brood` of the
      host user's configuration
      ([SEC-home-reached-by-named-folders §4](SEC-home-reached-by-named-folders.md)).
18. **A GitHub remote.** For `logins.gh` `auto`, Brood looks for a GitHub remote of the local
    folder.
    - Brood must read each `remote.<name>.url` and `remote.<name>.pushurl` of the repository that
      holds the folder.
    - Brood must run no hook and no program that the repository names to read them.
    - A remote is a GitHub remote where its host is `github.com`, without regard to case.
    - Its URL may be of `https`, of `ssh`, or of the form `user@host:path`. A URL of another form
      is no GitHub remote.
    - Brood must read each URL as it stands, before any `insteadOf` of git's configuration.
    - A folder in no repository has no GitHub remote. So has one whose remotes Brood cannot read.
    - `brood up` must name the outcome of `auto` in the phase `logins-by-remote`: the remote it
      found, or that it found none.
    - A Git URL gets no login by this clause. For a Git URL, the web UI reads the URL itself as its
      remote, for the preset of clause 12.

**Out of scope:**

- a login of another account than the host's, and two logins of one program in a Workspace;
- a copy of a login's file that a process in the Workspace made;
- what Brood binds over Claude Code's base, and where its data lies, which
  [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) decides;
- git's configuration, its user, and `gh` as git's credential helper, which
  [SEC-git-config-in-a-volume](SEC-git-config-in-a-volume.md) decides;
- other mounts into the home, and each mount that reaches a login's folder, which
  [SEC-home-reached-by-named-folders](SEC-home-reached-by-named-folders.md) decides;
- a GitHub Enterprise host, which `auto` does not find, and an alias of `~/.ssh/config` for
  `github.com`: the user sets `on`;
- a default for all Git URLs, and a choice made by a `devcontainer.json`;
- trust in a branch, a commit, or a signature, and a check of who wrote what a repository holds;
- trust that covers the host's commands, ports, or display;
- tokens given as variables, and limits of a token's rights, which the user sets where it is made;
- a broker that keeps the tokens on the host and lends their use, and a firewall for a Workspace's
  network;
- a `${localEnv:...}` of other variables of the host, which another ADR decides;
- a login the host keeps in the macOS keychain or a keyring;
- `~/.claude.json` where no `CLAUDE_CONFIG_DIR` is set;
- a third program beside Claude Code and `gh`.

## Latitude

None.

## Alternatives considered

- **Keep the profiles of `gh`** — a second GitHub account for some repositories. The maintainer
  wants none, and each profile is signed into anew.
- **Keep the profiles of Claude Code alone** — its transcripts and settings stay apart from the
  host's. The proposed
  [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) keeps the data apart
  for each Workspace, and the login stays one.
- **Bind `hosts.yml` read-only** — no process in a Workspace can change the host's login. But
  `gh auth login` and `gh auth refresh` then fail inside it. The user leaves the Workspace for the
  host to renew a token.
- **The whole folder of `gh` writable** — `gh config set` and `gh alias set` work in a Workspace.
  But an alias with `!` is a shell command, and `editor`, `pager`, `browser`, and
  `http_unix_socket` name programs or sockets. One Workspace would set what the host and the others
  run.
- **The folder writable, with the host's `config.yml` read-only over it** — the aliases come from
  the host alone. But the first sign-in fails there: go-gh writes `config.yml` where `hosts.yml` is
  empty. The host's aliases would still reach each Workspace.
- **The login of `gh` always on** — one rule less. A project not on GitHub gets an access it has
  no use for.
- **No remote check, with `on` or `off` as the default** — nothing to read in the repository. With
  `on`, each project gets `gh`'s login. With `off`, each project on GitHub needs a choice at its
  start.
- **A remote of any host that `gh` knows** — it finds GitHub Enterprise. But it reads `hosts.yml`,
  the login's file, which clause 10 keeps closed.
- **One key `logins.default` with the grammar of a choice** — no change of the settings. But the
  maintainer wants the two programs apart, and the grammar has no word for `auto`.
- **An option of its own, such as `--gh on|off`** — the CLI reads well. But the label, the trusted
  entries, and the API need one word for both all the same. `--logins host:claude` says it already.
- **`auto` in the grammar of a choice** — a trusted entry could follow the remote too. But a Git
  URL is its remote, so an entry's host already says it. The web UI's preset does the rest.
- **Read a profile of an older record as `host`** — no Workspace loses a login. But a login meant
  for another account would become the host's full access.
- **Read the records of an older Brood on: a profile as withheld, `logins.default` as the two
  keys** — no setting or trusted entry has to be made anew after the update. But each record
  costs a reading of its own in the code, its tests, and the web UI, and the maintainer decided on
  2026-12-22 that the containers and settings of an older Brood need not work on.
- **Keep starting a container whose label names a profile** — no refusal after the update. But
  Brood would start a container with a login it no longer decides.
- **Refuse every rebuild of a container whose label Brood cannot read** — no rebuild of a label
  Brood cannot read. But the user would have to remove the container, where a rebuild with a
  choice makes it anew.
- **The switch of `gh` for every Git URL** — one start form for all. But an untrusted URL would get
  `gh`'s login by one click, which the trusted sources exist to prevent.
- **Drop `logins.default` unread** — no migration, as decided. A user who set `none` gets both
  logins after the update, until they set the new keys; `brood settings` names the old key as
  one it does not know.
- **No switch of `gh` in the start form** — the decision of 2026-12-20. The maintainer wants to
  turn `gh` on at the start, and the switch chooses no account.
- **Leave the mounts to the Definition, isolate on request** — a Definition without the mounts asks
  for a login in every Workspace.
- **Share with every Workspace, with no way to keep the logins out** — an earlier decision. An agent
  in a repository nobody on the host read runs with the host's access to Claude and GitHub.
- **The question at each start of a Git URL** — an earlier decision. The user confirms it for each
  repository of their own until they no longer read it.
- **Single repositories alone, without `*`** — the narrowest list, with one entry for each
  repository.
- **A trusted source counts as a local folder** — one rule for both, but its `initializeCommand`
  would run on the host unasked, as the user.
- **A trusted source gets the settings' default** — no choice for each entry. But each trusted URL
  would get Claude Code's login, whatever the entry's owner is.
- **Trust the clone's `origin`** — nothing to record, but an agent in a Workspace writes the
  `.git/config` of its clone.
- **Record the clone's place in place of a mark** — no mark in the clone. But Docker and Podman each
  have a volume `dc-projects`, and a place in one would pass for the same place in the other.
- **Keep the Definition's mounts, or refuse a Definition that mounts a withheld login** — earlier
  decisions. The maintainer wants one rule for where a login comes from.
- **Refuse a login's file by its path** — no change of the Brood Server. A symbolic link in the
  Workspace gets around it.
- **Tokens in a settings file, given as variables, or copied** — whoever asks the engine about the
  container reads them, and neither program renews them. A copy outlives its revocation on the
  host.
- **A broker on the host that lends the use of a token, or a firewall in each Workspace** — the
  token never enters the Workspace. But a broker needs a proxy for Claude Code and a credential
  helper for git. A firewall needs `NET_ADMIN` and a list of hosts to keep.

## Sources / Prior art

- [SEC-logins-one-source-per-program](SEC-logins-one-source-per-program.md), whose clauses this ADR
  restates.
- GitHub CLI, `gh help environment`: `GH_CONFIG_DIR`, `XDG_CONFIG_HOME`, and the variables of a
  token — <https://cli.github.com/manual/gh_help_environment>.
- go-gh, `pkg/config/config.go`: `writeFile` opens the file with `O_RDWR|O_CREATE|O_TRUNC` and the
  mode `0600`, and writes it in place —
  <https://github.com/cli/go-gh/blob/main/pkg/config/config.go>, read at commit `23185de` on
  2026-12-22.
- go-gh, `pkg/api/host.go` and `pkg/api/client_options.go`: each API client reads `api_host` from
  `hosts.yml`, and sends the host's token there —
  <https://github.com/cli/go-gh/tree/main/pkg/api>, read at commit `23185de` on 2026-12-22.
- GitHub CLI, `docs/api-host.md`: go-gh routes the API traffic of `gh` by `api_host`, and git
  operations are not covered — <https://github.com/cli/cli/blob/trunk/docs/api-host.md>, read on
  2026-12-22.
- GitHub CLI, `internal/config/refreshable.go`: "The configuration is written in place" —
  <https://github.com/cli/cli>, read on 2026-12-22.
- Claude Code, *Authentication*: the login in the configuration folder, refreshed by Claude Code —
  <https://code.claude.com/docs/en/authentication>, read on 2026-12-17.
- Git, `git-config`: `remote.<name>.url`, `remote.<name>.pushurl`, and `url.<base>.insteadOf` —
  <https://git-scm.com/docs/git-config>.
- Git, *GIT URLS*: the forms `https://`, `ssh://`, and `user@host:path` —
  <https://git-scm.com/docs/git-clone#_git_urls>.
- The XDG Base Directory Specification, `$XDG_CONFIG_HOME` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- The code that decides the logins, read on 2026-12-22: `crates/brood-core/src/profiles.rs`,
  `crates/brood-core/src/claude.rs`, `crates/brood-core/src/settings.rs`,
  `crates/brood-core/src/trust.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-api/src/logins.rs`, and `crates/brood-cli/src/main.rs`.
- The maintainer's decisions of 2026-12-22.
- [SEC-logins-given-from-host](SEC-logins-given-from-host.md), whose clauses this ADR restates.
- The code read on 2026-12-24, at release 0.9.1: `crates/brood-core/src/claude.rs`,
  `crates/brood-core/src/home.rs`, and `crates/brood-core/src/workspace.rs`, with the commits of
  `git log version/0.9.0..version/0.9.1`.
- The maintainer's choices of 2026-12-23 on the fixes of release 0.9.1, merged with pull request
  #121.

## Consequences

- Positive: a Workspace has no login to sign into anew. A renewal on the host, or in any Workspace,
  reaches each Workspace with that login.
- Positive: a project not on GitHub gets no login of `gh` unless the user asks.
- Positive: the module of profiles, its commands, and its endpoints go, and so does the removal of
  a profile in use.
- Positive: no older record widens a login. A profile it names is refused.
- Negative / trade-offs: each Workspace with a login holds the user's full access to that program.
  A token with few rights for one repository is no longer possible.
- Positive: each Workspace keeps its own `config.yml` of `gh`. No alias, editor, pager, or browser
  of one reaches the host or another Workspace.
- Negative / trade-offs: any process of a Workspace with `gh`'s login can rewrite `hosts.yml`, or
  sign the host out.
- Negative / trade-offs: it can also set `hosts.<host>.api_host`. go-gh routes each API request of
  that host there. So each later token of the host's `gh` and its extensions, and of the other
  Workspaces', goes to the host it names. Git's own traffic does not.
- Accepted: whoever does not want that turns the login of `gh` off for that Workspace.
- Negative / trade-offs: the share holds only while `gh` writes `hosts.yml` in place. A later `gh`
  that writes it by a rename breaks it. The test of *Enforcement* fails then, and this ADR is
  revised.
- Negative / trade-offs: the host's aliases and `gh config` settings do not reach a Workspace.
- Negative / trade-offs: each Workspace whose container an older Brood created with the whole
  folder of `gh` or of Claude Code is rebuilt once. Until then it does not start.
- Negative / trade-offs: a container whose label names a profile no longer starts. The user
  rebuilds it with a choice, or removes it with `brood rm`.
- Negative / trade-offs: a settings file that names a profile, in `logins.default` or a trusted
  entry, is refused until the user changes that value. A `logins.default` of `none` no longer
  withholds the logins.
- Negative / trade-offs: a user's profiles stay on the disk, unused, until the user removes them.
- Negative / trade-offs: `auto` misses GitHub Enterprise, an alias of `~/.ssh/config`, and a remote
  that `insteadOf` makes. The user sets `on` for them.
- Negative / trade-offs: an agent can add a GitHub remote to a local folder, and the next new
  Workspace of that folder gets `gh`'s login.
- Negative / trade-offs: the web UI's start form now offers a choice of a login again, for `gh`.
- Negative / trade-offs: everything the superseded ADR accepted as a trade-off of the trusted
  sources, the clones, and the mounts stays.
- Negative / trade-offs: a Git URL whose Workspace gets the host's logins no longer mounts a host
  folder of other clones. Under the choice `host`, the home gave such a folder once, but no
  Workspace mounts the home now.
- Positive: one rule refuses each mount that reaches a login, under every choice. The refusal of a
  login withheld by a mount is gone, and so is its field `logins`. A client finds the field on a
  refusal of a variable alone.

The clauses of SEC-logins-one-source-per-program, and those of SEC-logins-given-from-host:

| Old clause | New clause | What changed |
|---|---|---|
| 1 | 1 | a mount's source is compared as clause 4 says |
| 2 | 2 | the sources are `host` and `none`; another word is refused |
| 3 | 3 | `gh` by `hosts.yml` alone; Claude Code's folder is a base for another ADR |
| 4 | 4 | Claude Code's own data folder; old profiles; every link resolved; other refusals |
| 5 | 5 | a label that is no choice refused, rebuilt with a choice; old whole-folder mounts refused |
| 6 | 6 | no profiles; the old folder is not read |
| 7 | 7 | two keys, `logins.claude` and `logins.gh`; `logins.default` is not read |
| 8 | 8 | the sentence on a profile goes |
| 9 | 9 | sign-in, renewal, switch, and logout on the host or in a Workspace |
| 10 | 10 | nothing |
| 11 | 11 | `brood logins` keeps `trust` and `untrust` alone |
| 12 | 12 | two keys; the switch of `gh`, also for a trusted Git URL; an entry's preset |
| 13 | 13 | nothing |
| 14 | 14 | an entry that names a profile is a value not allowed |
| 15, 16 | 15, 16 | nothing |
| 17 | 17 | the sentence on a mount of the home now cites SEC-home-mounted-by-named-folders §1 |
| — | 18 | new: the GitHub remote |

This ADR keeps each clause of SEC-logins-given-from-host under its number, and changes clauses 1, 4,
6, and 17 alone. *Context* says how:

| Clause | What changed |
|---|---|
| 1 | it says how a mount's source compares, in place of clause 4's mounts |
| 4 | a variable of a login alone; a mount is the home's rule's, without the field `logins` |
| 6 | the home's rule keeps the folder `brood/logins` from a Workspace |
| 17 | the clones are checked whatever the choice; the home's rule keeps `clones.json` |

What moved with SEC-logins-given-from-host, on its acceptance:

- In the same change, the proposed
  [API-settings-file-with-program-keys](API-settings-file-with-program-keys.md) supersedes
  [API-settings-file-of-named-keys](API-settings-file-of-named-keys.md). It lists `logins.claude`
  and `logins.gh`, and cites clause 14 here for the trusted sources.
- In the same change, the proposed
  [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) decides what lies over
  Claude Code's base, and its data folder where the login is withheld.
- In the same change, the proposed
  [SEC-home-mounted-by-named-folders](SEC-home-mounted-by-named-folders.md) keeps the home from
  every Workspace, and [SEC-git-config-given-read-only](SEC-git-config-given-read-only.md) decides
  git apart from GitHub.
- Follow-up, a draft of the specification for the human: G-30 says "from the host or from a
  profile, a source for each program". It would say "from the host or none, for each program", and
  name the default of `gh` by its remote.
- Follow-up: the glossary's entry *Profile* goes, by the change that accepts this ADR.
- Follow-up: `docs/ARCHITECTURE.md` names the module `profiles` and the profile endpoints.
- Follow-up: a broker that keeps the tokens on the host, and a check of a container's binds before
  it starts again.

## Enforcement

Each test cites this ADR with a `Verifies:` marker once it is accepted, in place of the one it
supersedes. They lie in `crates/brood-core/src/claude.rs`, `crates/brood-core/src/lib.rs`,
`crates/brood-core/src/home.rs`, `crates/brood-core/src/logins.rs`,
`crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/trust.rs`,
`crates/brood-core/src/clones.rs`, `crates/brood-core/src/workspace.rs`,
`crates/brood-core/src/settings.rs`, `crates/brood-server/src/files.rs`,
`crates/brood-api/tests/api.rs`, `crates/brood-api/tests/page/mod.rs`,
`crates/brood-cli/tests/claude.rs`, `crates/brood-cli/tests/gh.rs`, and
`crates/brood-cli/tests/settings.rs`.

These tests of the superseded ADR keep what they check:

- a local folder's Workspace gets the default, and a Git URL's gets none without a choice;
- each choice gives the logins of the programs it names, and withholds the other;
- a choice that names a program twice is refused, and one with equal sources is shortened;
- a program is installed without its login, and its login is given without the installation;
- a mount of the Definition is left out and named, for a login given and for one withheld;
- each conflict of clause 3 is refused;
- each `${localEnv:...}` of clause 4 of a withheld login is refused before any call to the engine;
- the home's rule refuses a mount below Claude Code's folder outside the home, under every choice;
- that rule refuses a mount of `gh`'s folder outside the home too;
- the API's refusal names its programs;
- the file endpoint refuses a login's file by its path, by a symbolic link, and by a hard link;
- an existing container keeps its logins, and the phase `not-applied` names another choice;
- a label of the logins that Brood cannot read is refused by name, for a start and a rebuild;
- each case of the trusted sources and the clones that the superseded ADR lists.

These tests set `logins.default` or name a profile, and change with the keys and the grammar:

- `a_start_refused_for_a_login_leads_to_the_section_that_gives_it`, the helper `rebuilt`, and
  `a_rebuild_refused_for_a_login_leads_to_the_section_of_its_program`, in
  `crates/brood-api/tests/page/mod.rs`;
- `the_logins_a_start_gives_without_a_choice_are_told_for_a_folder_and_a_url`, in
  `crates/brood-api/tests/api.rs`;
- the refusal of an entry that names `no-such-profile`, in `crates/brood-core/src/settings.rs`.

These tests of profiles go with the code they test:

- `a_choice_is_host_none_or_a_profiles_name`,
  `a_profile_is_made_for_its_user_alone_listed_and_removed`,
  `a_profile_is_not_removed_while_a_containers_label_of_the_logins_cannot_be_read`, and
  `a_profile_a_container_or_the_default_names_is_not_removed`, in
  `crates/brood-core/src/profiles.rs`;
- `a_profile_takes_the_place_of_each_mount_of_the_hosts_logins` and
  `what_remains_beside_a_profile_may_reach_no_login`, in `crates/brood-core/src/claude.rs`;
- `a_git_url_named_a_profile_gets_it_in_place_of_its_own_mount_of_the_login`, in
  `crates/brood-core/src/workspace.rs`;
- `login_profiles_are_made_chosen_at_a_start_and_kept_while_in_use`, in
  `crates/brood-api/tests/api.rs`;
- `a_login_made_in_one_workspace_of_a_profile_is_there_in_the_next`, in
  `crates/brood-cli/tests/claude.rs`;
- `login_profiles_are_added_listed_and_never_removed_unasked`, in
  `crates/brood-cli/tests/settings.rs`.

New tests check these:

- a choice that names a profile is refused, and the refusal says that Brood keeps no profiles;
- a container whose label names a profile, or is no choice, is refused for a start and a rebuild
  without a choice;
- a rebuild with a choice of such a container makes it anew, with the new label;
- `gh`'s login is a bind of `hosts.yml` alone, writable, and neither the folder nor `config.yml`;
- a missing `hosts.yml` is created empty with the mode `0600`, in a folder of the mode `0700`;
- the folder of `gh`'s target belongs to the remote user before a process of the user runs;
- so does each folder above it that the engine made, and `hosts.yml` keeps its owner;
- a container with a bind of the host's whole folder of `gh` or of Claude Code is refused at its
  start, and starts after a rebuild;
- `gh_writes_its_hosts_file_in_place_so_a_bind_of_it_stays_shared`, in a new
  `crates/brood-cli/tests/gh.rs`, runs `gh auth switch` on a stand-in `hosts.yml`;
- that test checks that the inode stays, and fails where a later `gh` writes by a rename;
- `logins.gh` `auto` gives `gh` with each form of a GitHub remote, and withholds it otherwise;
- a remote of another host, a folder in no repository, and an `insteadOf` give no login of `gh`;
- the phase `logins-by-remote` names the remote, or that none was found;
- `logins.claude` and `logins.gh` change apart, and each leaves the other as it is;
- `logins.default` is a key Brood does not know: it gives no default, and `brood settings` names it;
- a trusted entry that names a profile is refused as a value not allowed, naming the file and key;
- the start form's switch of `gh` is preset by the remote, and names the choice where turned;
- the start form offers the switch for a trusted Git URL, preset by its entry;
- the start form offers no switch for an untrusted Git URL, and names no login for it;
- the web UI presets `gh` for a trusted entry of `github.com` alone;
- no command lists or removes the folder `brood/logins`.

**Not mechanically decidable:** no test decides the phase `not-applied` of clause 5 yet for a
trusted entry. Its case is a choice given to an existing container without logins. The call's
case is decided by `a_container_keeps_the_logins_it_was_created_with_and_the_start_says_so` in
`crates/brood-core/src/workspace.rs`.
