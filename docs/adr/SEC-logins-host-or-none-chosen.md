# SEC-logins-host-or-none-chosen: Each program's login in a new Workspace is the host's or none, chosen by the call, the settings, a GitHub remote, or a trusted source

- **Status:** 🟢 accepted
- **Date:** 2026-12-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, `crates/brood-server/`, `crates/brood-client/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code

## Context

Claude Code and `gh` run in each Workspace (G-33). G-30 asks that the user give a new Workspace
the login of each program from the host or not at all, in the settings or at the start. The login
of `gh` may follow whether a local folder has a GitHub remote. A Git URL gets none, unless the user
listed its source as trusted and Brood made and recorded the clone.

Forces:

- **The host's folders hold the user's full access.** The host's own folders for both programs are
  `~/.claude` and `~/.config/gh`. They hold the user's access to Claude and GitHub, and the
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
- **Older records name profiles.** An earlier decision kept profiles of logins. A label
  `brood.logins`, the setting `logins.default`, and a trusted entry may name a profile that an
  older Brood made. Read as the host's login, such a name would widen what a Workspace gets. The
  maintainer decided on 2026-12-22 that the containers and settings of an older Brood need not work
  on: Brood refuses them, and a rebuild or a new value makes them anew.
- **Claude Code's data grows.** Its transcripts and caches of every project lie in one folder
  beside the login. [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md)
  keeps them apart for each Workspace. It binds them over the host's folder, which stays the base,
  so that the login and its lock stay one.
- **Another ADR refuses more mounts.**
  [SEC-home-via-workspace-and-logins](SEC-home-via-workspace-and-logins.md) refuses each mount of
  a Definition into the home but the Workspace folder and Brood's own mounts, whatever the logins.
  It refuses each mount that meets a login's folder too, wherever it lies. So clause 4 refuses no
  mount itself.

The maintainer decided these points on 2026-12-19, 2026-12-20, 2026-12-22, and 2026-12-23:

- The settings hold Claude Code and GitHub apart, each with its login, and git apart from both.
  [SEC-git-config-in-a-volume](SEC-git-config-in-a-volume.md) decides git.
- A Workspace gets each program's login from the host, or none. No profile is kept: a profile had
  to be signed into anew, and no second account is wanted.
- The login of `gh` is a writable bind of the host's `hosts.yml` alone, so that a renewal reaches
  each place, and each Workspace keeps its own `config.yml`.
- A local folder's default for `gh` follows its remote on GitHub, and the user may change it.
- The start form offers the switch of `gh` for a local folder and for a trusted Git URL. It is a
  switch, no choice of an account.
- A container whose label names a profile may be rebuilt with a choice of the call.
- A trusted entry names one repository or all repositories of an owner, each with its own choice.
- The trust covers logins alone, and the CLI and the web UI both change the list.
- In the web UI, a Git URL gets a login by the list of trusted sources alone.
- A mount that reaches a login is the home's rule's, under every choice. Its refusal names no
  `--logins`, and the API's carries no field `logins`. Pull request #121 made this so for release
  0.9.1.
- The clones of other repositories are checked whatever the logins. Before release 0.9.1, a folder
  of clones outside the home, such as one `start.cloneInto` names, passed under the choice `host`.

## Decision

We will give each program's login in a new Workspace from the host or not at all. The call
chooses, else the settings or a trusted source. That login takes the place of what the Definition
mounts.

1. **The host's folders.** The host's Claude Code configuration is the folder the host's
   `CLAUDE_CONFIG_DIR` names, otherwise `$HOME/.claude`. The host's `gh` configuration is the folder
   `GH_CONFIG_DIR` names, otherwise `$XDG_CONFIG_HOME/gh`, otherwise `$HOME/.config/gh`, as `gh`
   itself looks it up. Each folder reads as the kernel resolves it.
   - A mount of the Definition is a login's where the text's reading of its source names one of
     these folders. The two readings are those of
     [SEC-home-via-workspace-and-logins §2](SEC-home-via-workspace-and-logins.md).
   - The kernel's reading of that source may name no login's folder. The home's rule then judges
     the mount as any other, by clauses 2 to 4 of that ADR.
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
     ([SEC-home-via-workspace-and-logins §1](SEC-home-via-workspace-and-logins.md) to
     [SEC-home-via-workspace-and-logins §4](SEC-home-via-workspace-and-logins.md)).
   - That refusal names no `--logins`, and the API's carries no field `logins`
     ([SEC-home-via-workspace-and-logins §8](SEC-home-via-workspace-and-logins.md)).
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
   - [SEC-home-via-workspace-and-logins](SEC-home-via-workspace-and-logins.md) refuses a start of a
     container that mounts into the home, until it is rebuilt. That refusal holds beside this
     clause.
   - Brood must refuse a start of a container created with the mount of an older Brood, until it is
     rebuilt. That mount binds the host's whole folder of `gh`, or of Claude Code.
   - Brood tells such a mount by its source, on a container without the label `brood.claudeData` of
     [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md).
   - This refusal works as
     [SEC-home-via-workspace-and-logins §5](SEC-home-via-workspace-and-logins.md) says. It holds in
     place of this clause, for these mounts alone.
6. **No profiles.** Brood keeps no profile of logins.
   - Brood must not make, list, choose, or mount a profile.
   - Brood must not read, change, or remove the folder `brood/logins` of the host user's
     configuration, where an older Brood kept its profiles.
   - The home's rule keeps it from every Workspace, as part of the folder `brood`
     ([SEC-home-via-workspace-and-logins §4](SEC-home-via-workspace-and-logins.md)).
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
      ([SEC-home-via-workspace-and-logins §1](SEC-home-via-workspace-and-logins.md)).
    - The home's rule keeps `clones.json` from a Workspace, as it lies in the folder `brood` of the
      host user's configuration
      ([SEC-home-via-workspace-and-logins §4](SEC-home-via-workspace-and-logins.md)).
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
  [SEC-home-via-workspace-and-logins](SEC-home-via-workspace-and-logins.md) decides;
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

- **A login's folder compared by one reading** — an earlier text of clause 1 compared a mount's
  source with `..` removed and every symbolic link resolved. It did not stand: the home's rule reads
  each host path by two readings, and the code finds a login's mount by the text's reading.
- **One choice for both programs, from the host, a profile, or none** — an earlier decision, of
  2026-12-19. A profile was a pair of folders under `brood/logins/<name>` that the user signed
  into inside a Workspace. Under `host`, Brood kept a Definition's own mount of a login and added
  its own beside it. Under `none`, Brood refused each Definition that reached a login. It did not
  stand: a Workspace that needed `gh` alone got Claude Code's login too, and each NUC project was
  refused without its login, so the safe choice was the one that did not start.
- **The trusted sources as a decision of their own** — an earlier decision, of 2026-12-19, gave a
  Git URL the choice of a trusted entry, for a clone Brood made and recorded. It checked the clones
  of other repositories only where the choice was not `host`, since a Workspace with the host's
  logins could mount the whole home. It did not stand: it defined an entry's choice by a grammar
  that was replaced twice since, with no source for each program. Clauses 14 to 17 carry its rules.
- **A choice for each program, with a switch for each in the start dialog** — an earlier decision,
  of 2026-12-20. A word `host`, `none`, or a profile, followed by `:claude` or `:gh`, gave that
  program's login alone. Brood put its login in place of what the Definition mounts, and warned. It
  did not stand: the host's login of Claude Code beside a profile's token of GitHub was no choice.
  The dialog asked for an account where the user thinks of tools.
- **A source for each program, and no logins in the start dialog** — an earlier decision, of
  2026-12-20. `host:claude,work:gh` gave each program its own source, and the start dialog asked
  only which programs to install. It did not stand: G-30 lets the user choose at the start, and the
  trusted sources still read the older grammar. A design revision restated both in one decision.
- **One source for each program: the host, a profile, or none** — an earlier decision, of
  2026-12-22, which stated the source for each program and the trusted sources whole. It did not
  stand: the maintainer dropped the profiles, made `gh` follow the project's GitHub remote, set
  the two programs apart in the settings, and gave the start form a switch of `gh`.
- **The host's login or none, with the logins' own refusal of a mount** — an earlier decision, of
  2026-12-22, this decision before release 0.9.1. A withheld login refused each mount that reached
  it, naming `--logins` and the field `logins`. The clones of other repositories were checked only
  where the choice was not `host`. It did not stand: the home's rule refused first each mount that
  refusal would refuse, under every choice. A folder of clones outside the home passed under
  `host`, although no Workspace mounts the home any more.
- **Keep the profiles of `gh`** — a second GitHub account for some repositories. The maintainer
  wants none, and each profile is signed into anew.
- **Keep the profiles of Claude Code alone** — its transcripts and settings stay apart from the
  host's. [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) keeps the
  data apart for each Workspace, and the login stays one.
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
- **Remember the consent for one repository** — nobody writes a pattern, and nothing new is trusted
  unseen. An owner with many repositories answers once for each. An entry without `*` does the
  same.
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
- **Clone anew at each start of a trusted URL** — no record at all, but work not pushed is lost.
- **Keep the Definition's mounts, or refuse a Definition that mounts a withheld login** — earlier
  decisions. The maintainer wants one rule for where a login comes from.
- **The user sets `CLAUDE_CONFIG_DIR` and `GH_CONFIG_DIR` before `brood`** — it works for one
  account at a time. A Definition that binds `~/.claude` is refused then, as two mounts meet.
- **Brood runs the login on the host** — it needs `claude` and `gh` there, which a host without them
  does not have.
- **Refuse a login's file by its path** — no change of the Brood Server. A symbolic link in the
  Workspace gets around it.
- **Tokens in a settings file, given as variables, or copied** — whoever asks the engine about the
  container reads them, and neither program renews them. A copy outlives its revocation on the
  host.
- **A broker on the host that lends the use of a token, or a firewall in each Workspace** — the
  token never enters the Workspace. But a broker needs a proxy for Claude Code and a credential
  helper for git. A firewall needs `NET_ADMIN` and a list of hosts to keep.

## Sources / Prior art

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
- Git, `safe.directory`: a list of the user's alone, which a repository cannot change, where a
  trailing `/*` covers the repositories below — <https://git-scm.com/docs/git-config>, read on
  2026-12-19.
- Visual Studio Code, *Workspace Trust*: a trusted parent folder covers its subfolders —
  <https://code.visualstudio.com/docs/editing/workspaces/workspace-trust>, read on 2026-12-19.
- GitHub Codespaces, *GPG verification*: a selected list of trusted repositories is recommended over
  all —
  <https://docs.github.com/en/codespaces/managing-your-codespaces/managing-gpg-verification-for-github-codespaces>,
  read on 2026-12-19.
- The XDG Base Directory Specification, `$XDG_CONFIG_HOME` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- The code that decides the logins: `crates/brood-core/src/logins.rs`,
  `crates/brood-core/src/claude.rs`, `crates/brood-core/src/settings.rs`,
  `crates/brood-core/src/trust.rs`, `crates/brood-core/src/clones.rs`,
  `crates/brood-core/src/home.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-api/src/logins.rs`, and `crates/brood-cli/src/main.rs`.
- The commits of `git log version/0.9.0..version/0.9.1`, read on 2026-12-24, and pull request #121.
- The maintainer's decisions of 2026-12-19 to 2026-12-23.

## Consequences

- Positive: a Workspace has no login to sign into anew. A renewal on the host, or in any Workspace,
  reaches each Workspace with that login.
- Positive: a project not on GitHub gets no login of `gh` unless the user asks.
- Positive: Brood keeps no profiles, and so no command, endpoint, or removal of one.
- Positive: no older record widens a login. A profile it names is refused.
- Positive: each Workspace keeps its own `config.yml` of `gh`. No alias, editor, pager, or browser
  of one reaches the host or another Workspace.
- Positive: a NUC project of a trusted owner starts by its URL without a further option. The
  question that remains is for a source the user has not named, where it matters.
- Positive: one rule refuses each mount that reaches a login, under every choice. A client finds
  the field `logins` on a refusal of a variable alone.
- Negative / trade-offs: each Workspace with a login holds the user's full access to that program.
  A token with few rights for one repository is not possible.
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
- Negative / trade-offs: a container whose label names a profile does not start. The user rebuilds
  it with a choice, or removes it with `brood rm`.
- Negative / trade-offs: a settings file that names a profile, in `logins.default` or a trusted
  entry, is refused until the user changes that value. A `logins.default` of `none` no longer
  withholds the logins.
- Negative / trade-offs: a user's profiles stay on the disk, unused, until the user removes them.
- Negative / trade-offs: `auto` misses GitHub Enterprise, an alias of `~/.ssh/config`, and a remote
  that `insteadOf` makes. The user sets `on` for them.
- Negative / trade-offs: an agent can add a GitHub remote to a local folder, and the next new
  Workspace of that folder gets `gh`'s login.
- Negative / trade-offs: an entry with `*` trusts repositories that do not exist yet. Whoever may
  create one under that owner, or push to one, can write a Definition that reaches the login.
- Negative / trade-offs: the user confirms an entry once and reads no later change of the
  Definition. An agent in a trusted repository's own Workspace can change its Definition, and the
  next new container of that clone starts by the changed one.
- Negative / trade-offs: a clone without a mark starts without a login, until the user names
  `--logins` or Brood clones it anew.
- Negative / trade-offs: a Git URL's Definition that mounts the whole volume `dc-projects`, as one
  written for VS Code may, does not start.
- Negative / trade-offs: a Git URL's Definition may still bind folders of the host outside the
  home. One that binds an engine's own files can reach any clone. One that binds a folder first
  named by `--into` later can reach the clones made there.
- Negative / trade-offs: a bind from within a clone on the host is resolved by the engine at each
  start of the container. An agent can put a symbolic link there meanwhile.
- Negative / trade-offs: an entry names no user of an `ssh` URL. On a host where a path lies in the
  user's home, the same entry covers each user's repository.
- Negative / trade-offs: the web UI's start form offers a choice of a login, for `gh`.
- Negative / trade-offs: a Git URL whose Workspace gets the host's logins mounts no host folder of
  other clones.
- Follow-ups: a broker that keeps the tokens on the host, and a check of a container's binds before
  it starts again.

## Enforcement

Tests cite this ADR with a `Verifies:` marker, a whole test module or a test by itself. They lie in
`crates/brood-core/src/claude.rs`, `crates/brood-core/src/clones.rs`,
`crates/brood-core/src/home.rs`, `crates/brood-core/src/labels.rs`,
`crates/brood-core/src/lib.rs`, `crates/brood-core/src/logins.rs`,
`crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/settings.rs`,
`crates/brood-core/src/trust.rs`, `crates/brood-core/src/workspace.rs`,
`crates/brood-server/src/files.rs`, `crates/brood-api/tests/api.rs`,
`crates/brood-api/tests/page/mod.rs`, `crates/brood-cli/tests/claude.rs`,
`crates/brood-cli/tests/gh.rs`, and `crates/brood-cli/tests/settings.rs`. Among them:

- the choice and its grammar (clause 2): `a_choice_is_host_or_none_and_a_profile_is_refused` in
  `logins.rs`, and `brood_keeps_no_profiles_and_names_host_and_none` in the CLI's `settings.rs`;
- who chooses (clauses 2 and 7):
  `the_default_logins_hold_for_a_local_folder_and_never_for_a_git_url`,
  `a_git_urls_workspace_gets_the_logins_only_on_request`, and
  `share_logins_reaches_the_start_of_a_git_url`;
- the logins given (clause 3):
  `ghs_hosts_file_lies_where_the_definition_mounts_its_folder_and_takes_that_place`,
  `the_folders_the_engine_makes_for_ghs_login_go_to_the_remote_user`, and the engine test
  `ghs_login_is_its_hosts_file_alone_writable_shared_and_its_folder_the_users`;
- the logins withheld and the home's rule beside them (clause 4):
  `a_git_urls_definition_reads_no_login_variable_of_the_host_without_the_request`,
  `a_git_urls_mount_reaches_no_login_by_any_form`,
  `a_git_urls_bind_that_reaches_a_login_is_refused_as_a_mount_of_the_home_by_any_choice`,
  `a_local_folder_refused_for_the_logins_names_each_program_it_reaches`,
  `broods_own_folders_outside_the_home_are_refused_as_mounts`, and
  `a_start_refused_for_the_logins_names_their_programs_in_a_field_of_its_own`;
- what a container keeps (clause 5):
  `a_container_keeps_the_logins_it_was_created_with_and_the_start_says_so`,
  `a_container_whose_label_of_the_logins_brood_cannot_read_is_refused_from_every_source`,
  `a_label_that_is_no_choice_is_refused_but_for_a_rebuild_with_a_choice`,
  `a_label_brood_cannot_read_is_refused_but_made_anew_by_a_choice`, and
  `the_logins_carry_over_and_an_option_wins`;
- no profiles (clauses 6 and 11):
  `brood_keeps_no_profiles_and_leaves_those_of_an_older_brood_alone`;
- the default and the keys (clause 7):
  `the_logins_of_a_folder_are_two_keys_and_logins_default_is_unknown`,
  `the_logins_of_a_folder_are_set_apart_and_logins_default_is_unknown`, and
  `a_profile_an_older_brood_wrote_is_a_value_not_allowed`;
- the mounts replaced and named (clause 8):
  `a_git_urls_own_mount_of_a_login_is_left_out_by_any_form_and_named` and
  `a_git_url_that_mounts_the_login_folder_starts_without_it`;
- signing in (clause 9): `a_login_the_host_lacks_is_named_and_what_its_file_holds_reaches_no_phase`,
  and `gh_writes_its_hosts_file_in_place_so_a_bind_of_it_stays_shared` in
  `crates/brood-cli/tests/gh.rs`, which fails where a later `gh` writes by a rename;
- no secret through Brood (clause 10): `a_logins_file_is_shown_by_no_path_and_by_no_link` and
  `the_file_of_a_login_is_not_sent`;
- the web UI (clause 12):
  `the_start_dialog_asks_what_to_install_and_tells_the_logins_it_does_not_ask_for`,
  `a_start_refused_for_a_login_leads_to_the_section_that_gives_it`,
  `a_start_of_a_workspace_whose_label_names_a_profile_says_how_to_make_it_anew`,
  `a_start_again_names_the_old_containers_choice_and_a_rebuild_names_none`,
  `a_rebuild_refused_for_a_login_leads_to_the_section_of_its_program`,
  `the_web_ui_asks_before_a_source_gets_more_logins`, and
  `the_logins_a_start_gives_without_a_choice_are_told_for_a_folder_and_a_url`;
- the trusted sources (clauses 14 to 16): `an_owner_whose_name_ends_in_git_is_no_other_owner`,
  `one_trusted_source_is_set_and_taken_off_beside_the_others`,
  `a_source_is_trusted_and_taken_off_the_list`,
  `a_trusted_source_gives_logins_alone_and_says_why_a_definition_is_refused`, and
  `a_trusted_urls_workspace_reaches_no_port_and_no_display_of_the_host_by_its_entry`;
- the clones Brood knows (clause 17):
  `a_trusted_source_gives_its_logins_to_a_clone_brood_recorded_and_to_no_other`,
  `a_clone_whose_mark_is_recorded_for_another_url_is_refused_for_every_choice`,
  `a_mark_borrowed_from_another_clone_by_a_link_or_a_copy_gives_no_login`,
  `a_git_urls_definition_mounts_no_other_clone`,
  `a_new_containers_mount_of_the_volume_of_clones_is_refused_per_source_but_a_local_folders`, and
  `the_record_names_no_host_a_clone_may_not_have_come_from`;
- the GitHub remote (clause 18):
  `gh_follows_a_github_remote_where_logins_gh_is_auto_and_never_for_a_git_url`.

**Not mechanically decidable:** no test decides the phase `not-applied` of clause 5 yet for a
trusted entry. Its case is a choice given to an existing container without logins. The call's
case is decided by `a_container_keeps_the_logins_it_was_created_with_and_the_start_says_so` in
`crates/brood-core/src/workspace.rs`.
