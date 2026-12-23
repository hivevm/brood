# Spec: the home kept out, logins from the host without profiles, git's configuration read-only, and Claude Code's data per Workspace

## Problem

A user who runs several Workspaces meets these gaps:

- A Definition may mount the host user's home, or a folder of it. A Workspace that does so can
  write the cache of the verified copies of Claude Code and `gh`, Brood's settings and trusted
  sources, other Workspaces' display cookies, or a `curl` on the host's `PATH`. So one Workspace
  chooses what another installs, `gh` as root included.
- Login profiles have to be signed into anew, and nobody wants a second account. `gh`'s login goes
  to every project of a local folder by default, also to one that is not on GitHub.
- The settings of Claude Code and of GitHub stand in one key, `logins.default`, and the dialog
  mixes them.
- A Workspace has no git configuration. A commit has no name and no address, and `git push` over
  HTTPS does not find `gh`'s token, although the login is mounted.
- Every Workspace with Claude Code's login shares the host's whole Claude Code folder, writable. It
  reads every other project's transcripts, may change the user's settings, hooks, skills and
  plugins for the host and all others, and its sessions collide with theirs. The data grows on
  the home's disk.

## Solution

- **The home stays out.** A Definition's mount into the home, or of a folder that holds it, is
  refused by name before the engine, with what to do. The Workspace folder and Brood's own mounts
  pass. A container that has such a mount does not start until it is rebuilt. The host's `curl`
  comes only from a folder outside the home.
- **Logins from the host, or none.** Each program's login is the host's or none. Profiles, their
  commands, and their endpoints are gone. Claude Code's login is on by default. `gh`'s follows the
  project: a local folder with a GitHub remote gets it, one without gets none, and the user may
  turn it on or off in the settings or with a switch of the start form. A trusted Git URL gets
  that switch too.
- **`gh` by its login file alone.** A Workspace gets the host's `hosts.yml` alone, writable, so a
  sign-in, renewal, switch, or logout anywhere reaches everywhere. Each Workspace keeps its own
  `config.yml`, so no Workspace sets the aliases or programs the host's `gh` runs.
- **git's configuration, read-only.** A new Workspace gets the host's git configuration, a git
  profile's (a name, an address, and optionally a signing key, entered in the settings), or none.
  It is chosen at the start, for a local folder and a Git URL alike. Brood mounts a snapshot
  read-only at git's system level, so `git config --global` still works in the Workspace. With
  `gh`'s login, `git push` to GitHub uses `gh` without an option.
- **Claude Code's data per Workspace.** The login stays one, shared by the host and every
  Workspace that has it. Each Workspace keeps its transcripts, sessions, plans, caches and the
  rest of each use in a folder of its own, under a data folder the user names. The user's settings
  and everything else at the top of the host's folder come read-only. The plugins load from a
  read-only seed. Removing a Workspace asks whether to keep its data, and kept folders can be
  listed and removed.
- **Settings by program.** The settings dialog shows Claude Code, GitHub, and git each in a
  section of its own. A key belongs to one topic, and a change of one leaves the others as they
  were.

## Existing behaviour

What changes, and the tests that pin it today:

- **Mounts of the home pass.** `refuse_copy` in the module `claude` lets a mount that holds the home
  pass, and `refuse_ways` refuses ways to a login only where it is withheld. The tests of the module
  `claude` that refuse a mount of the copies and ways to a withheld login keep what they check. A
  Definition that mounts `~/.ssh`, `~/.m2`, `~/.gitconfig` and the like starts today. After this
  work it is refused by name; its user drops the mount or moves the folder. An existing container
  with such a mount is refused at its start until rebuilt.
- **The host's `curl`.** `Copies::of_host` takes the first `curl` on `PATH`. The tests of
  the module `host_copy` pin the fallbacks; they stay, and a `curl` in the home now counts as none.
- **Profiles.** The module `profiles` holds the grammar of a choice with profile names, the
  profiles, and the reading of the label `brood.logins`. The CLI's `brood logins add/rm/ls`, the
  API's `/api/v1/logins` endpoints, and the settings dialog offer them. The tests that the
  superseding ADR lists as going go with them. Those it lists as kept move to it by the map and
  keep what they check: the default, the choice per program, the refusals of clause 3 and 4, the
  file endpoint, the label kept, the trusted sources and clones.
- **Old records.** A label `brood.logins`, a trusted entry, or `logins.default` may name a profile.
  The containers and settings of an older Brood need not work on (the maintainer, 2026-12-22). A
  label that is no choice is refused for a start and for a rebuild without a choice, and a rebuild
  with a choice makes the container anew. A trusted entry with a profile is a value not allowed.
  `logins.default` is a key Brood does not know. The folder `brood/logins` is not read.
- **`gh`'s login.** Brood binds the host's whole `gh` folder today. After this work it binds the
  host's `hosts.yml` alone. An existing container with the old mount of the whole folder, told by
  its source, is refused at its start until it is rebuilt, as a mount of the home is. So each such
  Workspace is rebuilt once.
- **git.** Brood gives no git configuration today; nothing pins it. A container without the label
  `brood.git` gets the choice of a new Workspace at its rebuild.
- **Claude Code's folder.** Brood binds the host's whole folder writable at the target. The tests
  `claude_runs_with_the_hosts_logins_in_every_workspace` and the mount tests of the module `claude`
  pin the target and the variable; they change to the layout of the base with its overlays. An
  existing container with the whole folder, told by its source and the missing label of the data
  folder, is refused at its start until it is rebuilt. Its rebuild makes it anew with an empty data
  folder; its conversations from before stay in the host's folder.
- **Settings.** `brood settings`, `GET`/`PATCH /api/v1/settings`, and the dialog's sections of
  Claude Code, GitHub, Git sources, and Telemetry stay. `logins.default` goes from the list of
  keys; `logins.claude`, `logins.gh`, `git.default`, `git.profiles`, and `claude.dataFolder` come.
  The tests of the settings that the superseding ADR lists move to it by the map.
- **Removal.** `brood rm`, the API's removal, and the dialog keep the clone and ask while Sessions
  run (G-14). They now also ask about Claude Code's data, and keep it where nobody answers.

## Goals served

- G-34: the logins of Claude Code and `gh`, from the host or none, per program; its text changes
  by the acceptance (ticket 02).
- G-37: the new keys hold for the next start by the CLI or the UI, and an option wins.
- G-3, G-4: a start of a local folder and of a Git URL gets a git configuration and its Claude Code
  data folder.
- G-8, G-35, G-36: Claude Code runs with the shared login, and a Workspace lists only its own
  conversations.
- G-11: each refused mount is named with what to do.
- G-14, G-38: removal asks about the data; a rebuild keeps the data and the choices.
- G-10: the web UI offers what the CLI does: the switch of `gh`, the choice of git, the question
  of the data.
- *Threats & Forbidden Actions*: one Workspace is not trusted with another's files or credentials
  beyond what the user configured to share; no Workspace changes what the host runs.
- New criteria, drafted for the human in ticket 02: git's configuration of a new Workspace, and
  where Claude Code's data lies and what a removal does with it.

## User stories

1. As a user, I want a Definition that mounts my home or a folder of it refused by name, so that
   no Workspace changes what another installs or reads my other credentials.
2. As a user, I want the refusal to say what to do, so that I drop the mount or move the folder.
3. As a user with a container from before, I want its start refused until I rebuild it, so that
   an old mount of the home does not go on writing my cache.
4. As a user, I want my project's own folder and Brood's own mounts to keep working, so that the
   rule costs me only what reaches beyond the project.
5. As a user, I want each Workspace to get my host's logins without a second sign-in, so that I
   never manage an account twice.
6. As a user, I want `gh`'s login only where my project is on GitHub, unless I say otherwise, so
   that an agent elsewhere does not reach my GitHub account.
7. As a user, I want a switch for `gh` in the start form, preset and explained, so that I change
   the default for one start without the settings.
8. As a user, I want a sign-in or renewal of `gh` in a Workspace to reach the host and the others,
   so that I sign in where I work.
9. As a user, I want no Workspace to set the aliases or programs my host's `gh` runs.
10. As a user whose older Brood kept profiles, I want a container of a profile refused with how to
    rebuild it, and an old setting refused by its key, so that no login is widened.
11. As a user, I want my git identity in each Workspace, so that commits carry my name and address.
12. As a user with work and private repositories, I want git profiles chosen at the start, so that
    identities stay apart.
13. As a user, I want `git push` to GitHub to use `gh`'s login without options.
14. As a user, I want no Workspace to change my host's git configuration, nor read
    `git credential-store`'s tokens.
15. As a user, I want each Workspace's transcripts kept apart, so that a Workspace of a Git URL
    learns nothing of my other projects.
16. As a user, I want my Claude Code settings, skills, hooks and plugins to come from the host
    read-only, so that I change them in one place and no Workspace changes them for all.
17. As a user, I want Claude Code's data on a disk I choose.
18. As a user, I want a removal to ask whether to keep Claude Code's data, and to list and remove
    kept data later.
19. As a user, I want a rebuild to keep a Workspace's data, and a container from before made anew,
    its conversations left in the host's folder.
20. As a user, I want the settings of Claude Code, GitHub, and git in sections of their own, so
    that a change of one never changes another.

## Implementation decisions

- **Acceptance first.** The five ADRs are proposed. No ticket but 02 starts before the
  maintainer accepts them in ticket 02. That change flips the two superseded ADRs and moves their
  citations by the map lines `SEC-logins-one-source-per-program SEC-logins-given-from-host` and
  `API-settings-file-of-named-keys API-settings-file-with-program-keys`, by the steps of
  `propose-adr` for a superseding ADR. An accepted ADR that no test cites fails the traceability
  check. So the status line of each of the three new ADRs, which have no test yet, flips with the
  first ticket whose tests cite it: tickets 03 and 09. That of OPS-claude-data-kept-per-workspace
  flips with ticket 01, which, on the maintainer's word of 2026-12-22, checks by hand the
  Workspaces that tickets 12 to 14 make, before their pull request ships.
- **The home's rule** sits in `brood-core` beside the existing refusals of the logins and the
  engine's socket, in the one place where a Definition is checked for each source. It compares
  paths with `..` removed and every symbolic link resolved, the source's own included. It knows
  the folder `brood` of configuration, cache, data, and state, the data folder of Claude Code, and
  the host folders of both programs. It must tell Brood's own mounts from the Definition's, also on
  an existing container.
- **The choice of logins** keeps its grammar with `host` and `none` alone. The reading of the label
  `brood.logins` stays in one function, with a refusal that names how to rebuild. The module
  `profiles` goes. The settings gain the two login keys; `logins.default` is not read.
- **A GitHub remote** is read from the repository's own configuration files, without running git
  hooks or programs the repository names, before any `insteadOf`.
- **`gh`'s login** is one file bind at `hosts.yml` in the target folder. The engine makes that
  folder and the missing folders above it; Brood gives them to the Workspace's remote user before
  any process of the user runs, so `gh` writes its own `config.yml` there. Brood never changes the
  owner of `hosts.yml`.
- **git** gets a module of its own in `brood-core` for the snapshot, the git profiles' files, the
  mounts, the label `brood.git`, and the environment of the credential helper. The snapshot is
  written by a rename with modes `0700` and `0600`, and its content is never printed.
- **Claude Code's data** gets a module of its own in `brood-core`. It keeps the list of the places
  of each use and the list of shared entries in one place. Brood creates each missing place in the
  host's folder itself, with the mode `0700`, so that the engine creates none. Every symbolic link
  at the top of the host's folder refuses a start with the login, wherever it leads. It keeps the
  record `<name>.brood-source` beside each folder, and the label `brood.claudeData`. The CLI gains
  `brood claude-data ls/rm` and `brood rm --claude-data`; the API gains the list and removal of
  folders and `claudeData` on a removal.
- **The settings** list each key with its topic in `brood-core`, and the dialog shows a section per
  topic. Each ticket that adds a key adds it to the list, to `brood settings`, to the API, and,
  where a section exists, to the dialog.
- Each ticket updates `docs/ARCHITECTURE.md` and `docs/HANDBOOK.md` where they state what it
  changes, as the conventions' first entry asks.

## Testing decisions

- The refusals and mounts: unit tests in `brood-core` over the fake Backend, with a stand-in host
  folder and the closure of host variables, as the tests of the modules `claude` and `workspace` do.
  Each start option or refusal has a test per source: a local folder, a clone in the volume, and a
  clone in a host folder. Each refusal before the engine asserts that the fake engine got no call.
- The API: the API's tests over its in-process server, for refusals, settings,
  removal, and the lists.
- The web UI: the page tests of `brood-api`.
- The CLI: the CLI's tests of `brood settings`, and the engine tests of `brood-cli` where a run in a
  container decides: a write into a read-only mount, `hosts.yml` shared, git's levels and the
  credential helper, a write by rename in `projects/`. The Dev Container skips engine tests, so
  those run in CI.
- `gh`'s in-place write: a new engine-free test of `brood-cli` that runs `gh auth switch` on a
  stand-in `hosts.yml` and asserts its inode.
- The renewals of Claude Code's login: by hand, with a real login, in ticket 01, after tickets 12
  to 14, since no test of CI may hold a login. Ticket 01 ran no renewal; the backlog entry
  `claude-login-renewals-unchecked` keeps them.

## Out of scope

- A way to give a Workspace a folder of the home on purpose.
- A second account of either program, a token in a variable, and a broker for tokens.
- GitHub Enterprise, for `auto` and for git's credential helper.
- A private signing key or an agent for signing in a Workspace; git over SSH.
- `.claude.json` and `history.jsonl` per Workspace, and the MCP servers in `.claude.json`.
- Moving the data folders when `claude.dataFolder` changes, and their size in the web UI.
- Settings per project or per Workspace.

## ADR impact

New for this work, accepted by the maintainer on 2026-12-22 (ticket 02). The two superseding ADRs
are accepted. The status line of each of the three new ones flips with tickets 03, 09, and 01.
OPS-claude-data-kept-per-workspace stands as ticket 01 leaves it:

- SEC-home-mounted-by-named-folders;
- SEC-logins-given-from-host, superseding SEC-logins-one-source-per-program;
- SEC-git-config-given-read-only;
- OPS-claude-data-kept-per-workspace;
- API-settings-file-with-program-keys, superseding API-settings-file-of-named-keys.

Binding beside them, as the sensor of binding ADRs lists them for the paths of each
ticket, among others:

- OPS-programs-brought-from-host-copies, whose gap the home's rule closes;
- SEC-host-access-asked-each-start, for refusals before the engine;
- SEC-engine-socket-kept-out and API-subset-grown-by-accepted-adrs, for the checks of a
  Definition;
- SEC-host-display-for-workspace, whose cookie is one of Brood's own mounts;
- ARC-workspaces-recorded-as-container-labels, for the labels `brood.git` and `brood.claudeData`,
  and the record beside the data folder that lists no Workspace;
- API-workspace-rebuilt-from-its-definition, for what a rebuild keeps;
- OPS-one-collector-shown-per-signal, whose settings `claude.*` mean `claude.telemetry*`;
- API-ui-through-local-http-api and ARC-crates-with-local-api;
- OPS-agents-work-tickets-in-parallel, which keeps the mounts of credentials, the ADRs, and the
  specification with the maintainer.

No further ADR is needed. A finding of ticket 01 revises OPS-claude-data-kept-per-workspace, and
the code of tickets 12 to 14 with it, before their pull request ships and before ticket 01 flips
its status line.
