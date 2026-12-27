# SEC-logins-one-source-per-program: Each program's login in a new Workspace comes from one source, which the call, the settings, or a trusted source chooses

- **Status:** ⚪ superseded by [SEC-logins-given-from-host](SEC-logins-given-from-host.md)
- **Date:** 2026-12-22
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, `crates/brood-server/`, `crates/brood-client/`, the folder `brood` in the host user's configuration, every command that creates a Workspace or starts Claude Code
- **Supersedes:** [SEC-logins-sourced-per-program](SEC-logins-sourced-per-program.md), [SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md)

## Context

Two accepted ADRs decide where a Workspace's logins come from.
[SEC-logins-sourced-per-program](SEC-logins-sourced-per-program.md) decides a source for each
program, and [SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md) decides
which Git URLs get a login without an option. The design revision of 2026-12-22 read both against
the code:

- The second one defines a trusted entry's choice, in its clauses 2, 4, and 5, by the grammar of an
  ADR superseded twice since. That grammar has no source for each program. The code reads an
  entry's choice as it reads `--logins`, so an entry such as `host:claude,work:gh` passes.
- The first one's title says that no start dialog asks for the logins, while G-30 lets the user
  choose "in the settings or at the start". This ADR reads "at the start" as the call's option:
  `brood up --logins`, `brood rebuild --logins`, and the API's `logins` choose for one start. The
  web UI's start form shows the logins and chooses none, as the code does.
- The Brood Server and the client hold the refusal of a login's file, and neither crate stood in
  the *Applies to*.

This ADR states the decision whole. It changes nothing the code does. It keeps the clause numbers
of the first ADR, and the clauses of the second follow from clause 14 on.

Forces:

- **Claude Code and `gh` run in each Workspace** (G-33, G-30). The host's own folders for both are
  `~/.claude` and `~/.config/gh`. They hold the user's full access to Claude and GitHub, and the
  settings and transcripts of every project beside it.
- **A login is a file every process can read.** Whatever runs in a Workspace with a login, an agent
  included, can read it and send it away (*Threats & Forbidden Actions*).
- **One login does not fit every repository.** With the host's login, each repository gets the
  user's full access. With none, its user signs in again for each container. A pair of folders that
  Brood keeps apart, a profile, lies between the two.
- **Two programs, two accounts.** The maintainer wants Claude Code and GitHub apart, each with an
  account of its own.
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
- **The start form asked two questions.** It asked for "gh with its login": whether the program is
  installed, and whether it acts for the user. The first belongs to a start. The second is a
  standing choice for an account.

The maintainer decided these points on 2026-12-19 and 2026-12-20, and the revision keeps them:

- The web UI's start form asks only which programs to install.
- The settings hold Claude Code and GitHub apart, each with its login.
- Each program's login has a source of its own.
- A trusted entry names one repository or all repositories of an owner, each with its own choice.
- The trust covers logins alone, and the CLI and the web UI both change the list.
- In the web UI, a Git URL gets a login by the list of trusted sources alone.

## Decision

We will give each program's login in a new Workspace from one source, chosen by the call, else by
the settings or a trusted source. That login takes the place of what the Definition mounts.

1. **The host's folders.** The host's Claude Code configuration is the folder the host's
   `CLAUDE_CONFIG_DIR` names, otherwise `$HOME/.claude`. The host's `gh` configuration is the folder
   `GH_CONFIG_DIR` names, otherwise `$XDG_CONFIG_HOME/gh`, otherwise `$HOME/.config/gh`, as `gh`
   itself looks it up. A mount's source is compared with them after symbolic links are resolved,
   where the source exists.
2. **Choice.** A choice names a source for each program: `host`, `none`, or the name of a profile.
   It is written in one grammar, wherever it stands: an option, the API, a setting, a trusted
   entry, and the label of clause 5.
   - One word, such as `host` or `work`, holds for both programs.
   - A word followed by `:claude` or `:gh`, as in `host:gh`, holds for that program alone. The
     other login is withheld.
   - Two such words with a comma between them, as in `host:claude,work:gh`, give each program its
     own source.
   - Brood must refuse a choice that names a program twice, and `none` with a program.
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
       the one a variable names and the default beside it. So does the folder `brood` of the host
       user's configuration, which holds the settings, `clones.json`, and the profiles (clause 6).
       Paths compare with `..` removed and the symbolic links of their deepest existing
       folder resolved;
     - such a mount whose source is no absolute path, since the engine's view of it is unknown;
     - such a mount where no login folder can be told, since neither its variable nor `HOME` is set;
     - a `${localEnv:...}` of a variable in which that program takes a login. For `gh`, these are
       `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, and `GITHUB_ENTERPRISE_TOKEN`. For Claude
       Code, these are `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, and `CLAUDE_CODE_OAUTH_TOKEN`.
   - The API's refusal must name each such program, `claude` or `gh`, in its field `logins`. A
     client tells this refusal by that field.
5. **Kept.** A Workspace keeps the mounts its container was created with. A start of an existing
   container changes none, whatever it is asked. The label `brood.logins` on the container names the
   choice it was created with. A changed setting or trusted entry changes no container that exists.
   - Where the call asks an existing container for another choice, `brood up` must name it in the
     phase `not-applied`, with how to start anew.
   - So must it where a trusted entry gives a choice to an existing container without logins.
   - Brood may find a label of an existing container that is no choice of clause 2. Then it must
     refuse a start of that container from any source. It must refuse its rebuild, and the
     removal of any profile, too.
   - That refusal names the label, its text, and the Workspace. It says that `brood rm <name>`
     removes the container.
6. **Profiles.** A profile is the folder `brood/logins/<name>` under `$XDG_CONFIG_HOME`, else under
   `~/.config`. It holds the folders `claude` and `gh`, each with the mode `0700`. A name has 1 to
   32 characters out of `a-z`, `0-9`, and `-`, starts with a letter, and is neither `host` nor
   `none`. Brood must make a profile only where the user asks for it. A choice that names no profile
   must be refused by name. A profile stays a pair, also where a choice takes one login of it.
7. **Default.** The setting `logins.default` names the default choice for a local folder. Unset, it
   is `host`. The settings file is the one of
   [API-settings-hold-without-restart](API-settings-hold-without-restart.md), which the proposed
   [API-settings-file-of-named-keys](API-settings-file-of-named-keys.md) would restate.
   Brood must refuse to set it to a choice that names a profile that does not exist.
8. **Replaced and named.** The phase `logins-replaced` must name each mount of the Definition that
   Brood leaves out, with its source, its target, and what lies there now. The web UI must show that
   phase as a warning. Brood must not edit the `devcontainer.json`. With a profile, its folders are
   the ones that clause 3 mounts. Each refusal of clause 4 holds for what remains of the Definition.
9. **Signing in.** The user signs in inside a Workspace of the profile, with `claude` and
   `gh auth login`. The folders are writable, so that login serves each Workspace of the profile.
   Where a profile holds no login of a program that takes its login from it, `brood up` must start
   the Workspace all the same. It must say so in the phase `logins-missing`.
10. **No secret passes through Brood.** Brood must not read, copy, print, or log the content of a
    login's file, nor send it through the API. It tests for the file alone.
    - A login's file is `.credentials.json` in Claude Code's folder and `hosts.yml` in that of `gh`.
    - The API's file endpoint must refuse such a file by name, by whatever link or path it is asked
      for. For that, the Brood Server must compare the file it opened with the login's files in the
      Workspace, by device and inode. It must do so before it sends a byte.
    - The endpoint must refuse a file in a Workspace with a login whose Brood Server cannot compare.
11. **Managed in both places.** `brood logins` lists, makes, and removes profiles. The API offers
    the same. Brood must refuse to remove a profile that a Workspace's container names, running or
    not. It must refuse one that `logins.default` or a trusted entry names too.
12. **In the web UI.** The settings must offer the login of each program apart. They must offer
    whether a new Workspace gets it, and from which source. Each change must leave the other
    program's source as it is.
    - The start form must offer no choice of logins. It must show which login each program gets,
      and the trusted source that gives it, or that a Git URL is no trusted source. It must lead to
      the settings.
    - The web UI must name no choice for a new Workspace, so that clause 2 decides. Where it starts
      a Workspace again, it names the choice of the old container. A rebuild names none, and
      clause 2 keeps it.
    - Where Brood refuses a Definition for a withheld login, the web UI must lead to the settings.
      For a Git URL, it leads to the trusted sources, else to the section of the program. It must
      not offer to start with the host's logins.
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
    - Brood must refuse two entries that cover the same source, and an entry whose choice names a
      profile that does not exist.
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
    - Where the choice is not `host`, Brood must also refuse a host path that reaches the folder of
      that volume or of another recorded clone. The same holds for the folder around its own clone
      and for the one `start.cloneInto` names. With the host's logins, a Workspace may mount the
      whole home, which holds `clones.json` itself.
    - Clause 4 keeps `clones.json` from a Workspace, as it lies in the folder `brood` of the host
      user's configuration.

**Out of scope:**

- a profile changed in an existing container;
- two logins of one program in a Workspace;
- a copy of a login's file that a process in the Workspace made;
- settings, plugins, or memory copied from the host into a profile, or between profiles;
- a default for all Git URLs, and a choice made by a `devcontainer.json`;
- trust in a branch, a commit, or a signature, and a check of who wrote what a repository holds;
- trust that covers the host's commands, ports, or display;
- tokens given as variables, and limits of a token's rights, which the user sets where it is made;
- a broker that keeps the tokens on the host and lends their use, and a firewall for a Workspace's
  network;
- a mount of other host folders by a Git URL's definition, such as `~/.ssh`, and a `${localEnv:...}`
  of other variables of the host, which another ADR decides;
- a login the host keeps in the macOS keychain or a keyring;
- `gh` as git's credential helper, and `~/.claude.json` where no `CLAUDE_CONFIG_DIR` is set;
- a third program beside Claude Code and `gh`.

## Latitude

None.

## Alternatives considered

- **Keep the two ADRs** — nothing to write. A reader holds two records for one rule, and the
  second one's grammar of a choice stays that of an ADR superseded twice.
- **Restate the trusted sources alone, by the current grammar** — a smaller change. The two records
  still cross-reference each other for the choice, the default, and the label.
- **The logins as switches of the web UI's start form** — an earlier decision. One click gave a Git
  URL a login for one Workspace. It did not stand: the form then asks for an account where the user
  thinks of tools. The CLI and the API keep an option for one start.
- **Share with every Workspace, with no way to keep the logins out** — an earlier decision. An agent
  in a repository nobody on the host read runs with the host's access to Claude and GitHub.
- **One source for both programs, or the login of one alone** — an earlier decision. It did not
  stand: the maintainer wants Claude Code and GitHub apart, each with its own account.
- **The host's folders or none, and no profile** — an earlier decision. Nothing is to keep, but a
  repository gets the user's full access or asks for a login that is lost with its container.
- **The question at each start of a Git URL** — an earlier decision. The user confirms it for each
  repository of their own until they no longer read it.
- **Single repositories alone, without `*`** — the narrowest list, with one entry for each
  repository.
- **Remember the consent for one repository** — nobody writes a pattern, and nothing new is trusted
  unseen. An owner with many repositories answers once for each, and an entry without `*` does
  the same.
- **A trusted source counts as a local folder** — one rule for both, but its `initializeCommand`
  would run on the host unasked, as the user.
- **A trusted source gets `logins.default`** — no choice for each entry, so work and private
  repositories would share one login.
- **Trust the clone's `origin`** — nothing to record, but an agent in a Workspace writes the
  `.git/config` of its clone.
- **Record the clone's place in place of a mark** — no mark in the clone. But Docker and Podman each
  have a volume `dc-projects`, and a place in one would pass for the same place in the other.
- **Clone anew at each start of a trusted URL** — no record at all, but work not pushed is lost.
- **A setting for each program in place of `logins.default`** — each section of the settings would
  change a key of its own. But `--logins`, the trusted sources, and the label need one word for
  both all the same.
- **The settings' logins for each Git URL too** — no list to keep. Code nobody read would reach the
  user's accounts.
- **A second default for Git URLs** — fewer words at each start, but code nobody read gets an access
  without a question.
- **Leave the mounts to the Definition, isolate on request** — a Definition without the mounts asks
  for a login in every Workspace.
- **Two options, one for each program** — the CLI reads well. The settings, the trusted sources, and
  the label would each need a second value.
- **No login without the installed program** — one switch for both. But an image that brings its own
  `gh` would lose the login once Brood is told not to install one.
- **Keep the Definition's mounts, or refuse a Definition that mounts a withheld login** — earlier
  decisions. The maintainer wants one rule for where a login comes from. A refusal also keeps each
  NUC project cloned by its URL from starting until the user gives it the login.
- **Refuse a login's file by its path** — no change of the Brood Server. A symbolic link in the
  Workspace gets around it.
- **The user sets `CLAUDE_CONFIG_DIR` and `GH_CONFIG_DIR` before `brood`** — it works for one
  account at a time. A Definition that binds `~/.claude` is refused then, as two mounts meet.
- **An empty profile as the default** — the host's own folder is shared with nobody unasked. But
  each user signs in again after the update.
- **Tokens in a settings file, given as variables, or copied** — `claude setup-token`
  makes one for a year. Whoever asks the engine about the container reads it, and neither program
  renews it. A copy outlives its revocation on the host, and a login in one Workspace would not
  reach the others.
- **Only the credentials file shared, the settings apart** — a file replaced by a rename cannot
  replace a mount point, so a token refresh may not survive it.
- **Brood runs the login on the host** — it needs `claude` and `gh` there, which a host without them
  does not have.
- **A broker on the host that lends the use of a token, or a firewall in each Workspace** — the
  token never enters the Workspace. But a broker needs a proxy for Claude Code and a credential
  helper for git, and whether a subscription's login works through a proxy is not known. A
  firewall needs `NET_ADMIN` and a list of hosts to keep.

## Sources / Prior art

- [SEC-logins-sourced-per-program](SEC-logins-sourced-per-program.md) and
  [SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md).
- Claude Code, *Authentication*: a folder for each account, where a login lies, and `claude
  setup-token` — <https://code.claude.com/docs/en/authentication>, read on 2026-12-17.
- GitHub CLI, `gh help environment`: `GH_CONFIG_DIR`, `XDG_CONFIG_HOME`, and the variables of a
  token — <https://cli.github.com/manual/gh_help_environment>.
- The XDG Base Directory Specification, `$XDG_CONFIG_HOME` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- Visual Studio Code, *Workspace Trust*: a trusted parent folder covers its subfolders —
  <https://code.visualstudio.com/docs/editing/workspaces/workspace-trust>, read on 2026-12-19.
- Git, `safe.directory`: a list of the user's alone, which a repository cannot change, where a
  trailing `/*` covers the repositories below — <https://git-scm.com/docs/git-config>, read on
  2026-12-19.
- GitHub Codespaces, *GPG verification*: a selected list of trusted repositories is recommended over
  all —
  <https://docs.github.com/en/codespaces/managing-your-codespaces/managing-gpg-verification-for-github-codespaces>,
  read on 2026-12-19.
- The code that decides the logins, read on 2026-12-22: `crates/brood-core/src/profiles.rs`,
  `crates/brood-core/src/trust.rs`, `crates/brood-core/src/settings.rs`,
  `crates/brood-core/src/clones.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-api/src/lib.rs`, `crates/brood-api/src/logins.rs`,
  `crates/brood-api/web/app.js`, `crates/brood-api/web/settings.js`, and
  `crates/brood-cli/src/main.rs`.
- The design revision of 2026-12-22, which found the trusted entry's grammar out of date.

## Consequences

- Positive: one record decides where a login comes from, so a session reads one ADR where it read
  two, and no clause cites a superseded grammar.
- Positive: a trusted entry may give each program its own source, as the code and the web UI
  already allow.
- Positive: the refusal's field `logins`, the rebuild's kept choice, and the refused profile of a
  setting now stand in a decision.
- Positive: work and private accounts stay apart, and a repository can get a GitHub token with few
  rights.
- Positive: a NUC project of a trusted owner starts by its URL without a further option.
- Positive: a Workspace of a profile sees neither the transcripts nor the settings of the host's own
  Claude Code.
- Positive: a repository that needs `gh` alone gets no login of Claude Code.
- Positive: a Git URL whose Definition binds a login starts without it, where it was refused.
- Positive: a clone with a forged `origin` is refused for `--logins host` too, while it keeps its
  mark. Without a mark it passes there, since older clones have none.
- Negative / trade-offs: each process of a Workspace can read its profile and send it away. A
  profile limits the damage and does not prevent it.
- Negative / trade-offs: the Workspaces of one profile share its transcripts and settings, and one
  can change what the next one runs, such as a hook.
- Negative / trade-offs: the web UI gives no login to one Workspace alone. The user changes the
  settings, lists the source, or uses the CLI or the API.
- Negative / trade-offs: an entry with `*` trusts repositories that do not exist yet. Whoever may
  create one under that owner, or push to one, can write a Definition that reaches the login.
- Negative / trade-offs: the user confirms an entry once and reads no later change of the
  Definition. An agent in a trusted repository's Workspace can change it for the next container.
- Negative / trade-offs: a clone made before the marks has none, and starts without a login until
  the user names `--logins` or Brood clones it anew.
- Negative / trade-offs: what runs differs from what the Definition says where a mount is replaced.
  A mount the Definition makes read-only becomes writable where the login is given.
- Negative / trade-offs: a local folder's Workspace gets the host's own logins until the user sets
  another default.
- Negative / trade-offs: two clients that change one half of `logins.default`, or the list, at once
  can lose a change.
- Negative / trade-offs: a Git URL's Definition may still bind other folders of the host. One that
  binds an engine's own files can reach any clone. One that binds a folder first named by `--into`
  later can reach the clones made there.
- Negative / trade-offs: a bind from within a clone on the host is resolved by the engine at each
  start of the container. An agent can put a symbolic link there meanwhile.
- Negative / trade-offs: a Git URL's Definition that mounts the whole volume, as one written for VS
  Code may, no longer starts. A container made before keeps its mounts until it is removed.
- Negative / trade-offs: an older `brood` cannot read a choice with two sources, neither in the
  settings nor on a label.
- Negative / trade-offs: a Workspace with a login and a Brood Server of an older version shows no
  file in the UI until it starts again.
- Negative / trade-offs: a new profile starts without the user's settings and plugins.
- Negative / trade-offs: an entry names no user of an `ssh` URL. On a host where a path lies in the
  user's home, the same entry covers each user's repository.
- Follow-ups: a broker that keeps the tokens on the host, and a check of a container's binds before
  it starts again.

## Enforcement

Each test cites this ADR with a `Verifies:` marker once it is accepted, in place of the two it
supersedes. They lie in `crates/brood-core/src/claude.rs`, `crates/brood-core/src/lib.rs`,
`crates/brood-core/src/profiles.rs`, `crates/brood-core/src/rebuild.rs`,
`crates/brood-core/src/trust.rs`, `crates/brood-core/src/clones.rs`,
`crates/brood-core/src/workspace.rs`, `crates/brood-server/src/files.rs`,
`crates/brood-api/tests/api.rs`, `crates/brood-api/tests/page/mod.rs`,
`crates/brood-cli/tests/claude.rs`, and `crates/brood-cli/tests/settings.rs`. They check these:

- a local folder's Workspace gets the default, and a Git URL's gets none without a choice;
- each choice gives the logins of the programs it names, each from its source, and withholds the
  other;
- a choice that names a program twice is refused, and one with equal sources is shortened;
- the start form names no choice of logins, and shows what each program gets;
- the settings change one program's source and leave the other's;
- a program is installed without its login, and its login is given without the installation;
- a mount of the Definition is left out and named, for a login given and for one withheld;
- each conflict of clause 3 is refused;
- each other way of clause 4 to a withheld login is refused before any call to the engine, and the
  API's refusal names its programs;
- a profile takes the place of the host's folders, and is made for its user alone;
- the file endpoint refuses a login's file by its path, by a symbolic link, and by a hard link;
- an existing container keeps its logins, and the phase `not-applied` names another choice that
  the call asks of it;
- a profile in use is not removed, and neither is a profile that an entry names;
- a label of the logins that Brood cannot read is refused by name. Three tests decide it, for a
  start from every source, a rebuild, and the removal of a profile:
  `a_container_whose_label_of_the_logins_brood_cannot_read_is_refused_from_every_source` in
  `crates/brood-core/src/workspace.rs`, `a_label_of_the_logins_brood_cannot_read_is_refused_by_name`
  in `crates/brood-core/src/rebuild.rs`, and
  `a_profile_is_not_removed_while_a_containers_label_of_the_logins_cannot_be_read` in
  `crates/brood-core/src/profiles.rs`;
- a table of URLs and entries holds each form that matches;
- the same table holds those that must not match: `https://github.com@evil.example/hivevm/x`,
  `https://github.com.evil.example/hivevm/x`, a port, a `..`, and a path one level below the `*`;
- the entry without `*` wins, and `none` takes a repository out;
- a trusted URL starts with the choice of its entry, in the volume and with `--into`, and an option
  of the call wins over the entry;
- the start form shows the source of each program that a trusted entry gives;
- a trusted URL still runs no `initializeCommand`, and reaches no port and no display of the host;
- the phase `logins-trusted` names the entry;
- a reused clone gets the trusted logins with its recorded mark, and none without it;
- a clone with a forged `origin`, whose mark is recorded for another URL, is refused;
- a Git URL's Definition that mounts the whole volume, another clone's subpath, or the folder of
  another clone on the host is refused;
- the web UI's script asks before it adds an entry.

Three rules are decided by tests that do not cite this ADR yet. The first carries no marker, and
the other two cite other ADRs. Each cites this one too once it is accepted:

- a setting that names a profile that does not exist is refused:
  `a_change_not_allowed_changes_nothing` in `crates/brood-core/src/settings.rs`;
- a rebuild keeps the choice of the old container, and an option wins:
  `the_logins_carry_over_and_an_option_wins` in `crates/brood-core/src/rebuild.rs`;
- `brood logins trust` replaces an entry that covers the same source:
  `one_trusted_source_is_set_and_taken_off_beside_the_others` in
  `crates/brood-core/src/settings.rs`.

**Not mechanically decidable:** no test decides the phase `not-applied` of clause 5 yet for a
trusted entry. Its case is a choice given to an existing container without logins. The call's
case is decided by `a_container_keeps_the_logins_it_was_created_with_and_the_start_says_so` in
`crates/brood-core/src/workspace.rs`.
