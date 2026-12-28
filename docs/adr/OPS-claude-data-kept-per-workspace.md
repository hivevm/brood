# OPS-claude-data-kept-per-workspace: Each Workspace shares the host's Claude Code folder as its base, keeps the data of each use in a folder of its own, and reads the user's settings read-only

- **Status:** 🟢 accepted
- **Date:** 2026-12-22
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, the web UI's settings of Claude Code and its dialog to remove a Workspace, the setting `claude.dataFolder`, the folder it names, the volume of a Workspace without the login, and the host's Claude Code folder

## Context

Before this layout, Brood bound the host's whole Claude Code folder, writable, into each Workspace
that got the host's login. It is the folder `CLAUDE_CONFIG_DIR` names, otherwise `~/.claude`
([SEC-logins-host-or-none-chosen §1](SEC-logins-host-or-none-chosen.md)). Brood sets
`CLAUDE_CONFIG_DIR` in the container to the target
([SEC-logins-host-or-none-chosen §3](SEC-logins-host-or-none-chosen.md)), so Claude Code keeps
`.claude.json` in that folder too. So the host and every Workspace shared all of it:

- the login, `.credentials.json`: an access token, a refresh token, and their expiry;
- `.claude.json`: the account, onboarding flags, user-scope MCP servers, and an entry for each
  project path, mixed in one file;
- the user's own settings: `settings.json`, `CLAUDE.md`, `skills/`, `agents/`, `commands/`,
  `plugins/`, and more;
- the data of each use: `projects/` with transcripts and auto memory, `history.jsonl`,
  `file-history/`, `sessions/`, `session-env/`, `shell-snapshots/`, `plans/`, `tasks/`, `debug/`,
  `paste-cache/`, `uploads/`, `backups/`, and caches.

The maintainer wants the login global, without profiles, and the data of each project kept apart,
on a disk of the user's choice, since it grows large. Their answers of 2026-12-22 bind this ADR:

- One login serves the host and every Workspace, never a copy. The access token expires within
  hours, and a renewal replaces the refresh token. So copies would make each other invalid.
- Where one shared file cannot work, the host's folder is the base, and the data of each use is
  laid over it per Workspace.
- The user's own settings come from the host, read-only. A change is made on the host and holds
  everywhere.
- Data and caches are kept per Workspace, in a folder of its own, under a data folder the settings
  name.
- Removing a Workspace asks whether to keep its data.

Forces:

- **Each Workspace sees every other's work.** A Workspace of a Git URL that is trusted with the
  login reads every transcript of the host, and what they hold: file contents, command output,
  credentials a tool printed. Anthropic's documentation says so: transcripts are plaintext, and
  "OS file permissions are the only protection" ([claude-directory][dir]).
- **Each Workspace may change everyone's settings.** A process in a Workspace may write
  `settings.json`, whose `hooks` and `env` act on the host's next `claude`. It may install a
  plugin, or a skill, for all.
- **Sessions collide.** Claude Code's `sessions/` "can't tell … whether a session on another
  machine or in another container is running. If you share `~/.claude` between several machines or
  containers, a running session can be missing from `claude agents --json`" ([dir]).
  [API-conversations-listed-by-transcript §2](API-conversations-listed-by-transcript.md) reads the
  state of a conversation from that command.
- **Size.** Transcripts, `file-history/`, and the plugin cache grow with each use. The home's disk
  is not always the one the user wants them on.
- **How Claude Code writes its login.** The documentation does not say. The strings of its binary,
  version 2.1.352, name a temp file, a rename, and two locks: `.storage-write.lock` and
  `.oauth_refresh.lock`. They hold the messages "The login was not saved: a temp file that holds
  the new one is left at", and "make sure .credentials.json in your Claude configuration folder is
  writable and not in use". That points to a write by rename, under a lock that lies in the
  configuration folder. It is evidence, not proof.
- **A single file does not share well.** A bind of a single file pins its inode at the creation of
  the container. A rename onto the bound file fails inside the container, with `EBUSY`. A rename on
  the host replaces the inode, and the container keeps reading the old one. A lock in each
  Workspace's own folder would not stop two renewals at once, and the slower one spends a refresh
  token that is gone.
- **No variable moves the login.** Claude Code keeps `.credentials.json` in its configuration
  folder. The documentation names no variable for its path alone ([env-vars][env],
  [authentication][auth]).
- **Read-only plugins exist upstream.** `CLAUDE_CODE_PLUGIN_SEED_DIR` names a plugins folder that
  Claude Code reads and "never writes to". It has the layout of `~/.claude/plugins`, and may be
  mounted at another path than it was built at ([plugins for organizations][org]). Claude Code
  writes in its own `plugins/` at each start: the data of each plugin, `mcpb/`, synced plugins, and
  its records ([plugin loading][load]).
- **Settings may hold secrets.** The `env` block of `settings.json` may set `ANTHROPIC_API_KEY`,
  and `apiKeyHelper` may name a script that prints one. So the user's settings count with the login.
- **Brood keeps no secret.** [SEC-logins-host-or-none-chosen §10](SEC-logins-host-or-none-chosen.md)
  keeps the content of `.credentials.json` out of Brood.
- **The home.** [SEC-home-via-workspace-and-logins](SEC-home-via-workspace-and-logins.md) refuses a
  Definition's mounts into the home but for named folders.
  [SEC-home-via-workspace-and-logins §4](SEC-home-via-workspace-and-logins.md) lets Brood's own
  mounts of Claude Code pass. The binds of this ADR are Brood's own, and the data folder is a named
  folder of Brood's.

The specification has criteria that touch Claude Code: G-33 starts it, G-30 gives its login, G-34
chats with it, and G-35 lists a folder's conversations. G-16 removes a Workspace and keeps its
clone. G-32 asks what this ADR decides: a Workspace with the host's login shares that login, keeps
its conversations and data in a folder of its own on the host, and reads the user's settings
without changing them. A rebuild keeps that folder, and a removal asks whether to keep it.

The maintainer decided on 2026-12-22 that the Workspaces of an older Brood need not work on. A
container from before this layout is refused until it is rebuilt, and nothing of it moves.

The layout stands in `crates/brood-core/src/claude_data.rs`, which keeps the lists of clauses 5
and 7, and in `crates/brood-core/src/claude.rs`. The removal's `--claude-data` and `claudeData`
serve clause 10. `brood claude-data` and the API's `/api/v1/claude-data` serve clause 11.

## Decision

We will lay a folder of each Workspace's own over the places of each use in Claude Code's folder.
Where the login is given, the host's folder is the shared base, and its settings are read-only.

1. **The data folder.** The setting `claude.dataFolder` names the folder that holds the folders of
   the Workspaces. It is an absolute host path.
   - Unset, it is `brood/claude` under `$XDG_DATA_HOME`, else under `~/.local/share`.
   - The key joins those of
     [API-settings-file-with-program-keys §2](API-settings-file-with-program-keys.md). It holds
     for the next container.
   - It stands apart from the keys of `gh` and of git. No key of theirs may name it.
   - Brood must refuse a value that is no absolute path, or that is the home or holds it.
   - Brood must refuse one that is, lies in, or holds the host's folder of Claude Code or of `gh`.
   - Brood must refuse one that is, lies in, or holds a folder `brood` of the host user's
     configuration, cache, or state. The cache holds the verified copies of the programs.
   - Paths compare as [SEC-logins-host-or-none-chosen §1](SEC-logins-host-or-none-chosen.md) says.
2. **A Workspace's folder.** Each Workspace has the folder `<data folder>/<name>`, after its name.
   - Before it creates the container, `brood up` must create the folder, with the mode `0700`.
   - The label `brood.claudeData` on the container names the folder.
   - The target is the one [SEC-logins-host-or-none-chosen §3](SEC-logins-host-or-none-chosen.md)
     gives, also where the login is withheld. `CLAUDE_CONFIG_DIR` names it in the container.
   - Where the login is withheld, the folder holds nothing the container sees (clause 8).
   - Its refusals of two targets in one another and of `CLAUDE_CONFIG_DIR` in `remoteEnv` hold
     then too.
3. **Its record.** Brood must write the file `<name>.brood-source` beside the folder, in the data
   folder, never in it. It names the Workspace's source: the local folder, or the Git URL without a
   password.
   - No Workspace reaches the record, so none can rewrite it.
   - Removing the folder removes its record.
   - A new Workspace may take up a folder that exists only where the record names its source.
   - Brood must then name the folder in the phase `claude-data-kept`.
   - A folder whose places hold nothing, as where a pull failed, is taken up without that phase.
   - Otherwise `brood up` must refuse before the engine pulls, builds, or creates anything. The
     refusal names the folder, both sources, and `brood claude-data rm <name>`.
   - The volume of clause 8 carries the label `brood.source`, the source as the record names it.
   - The same holds for it: a new Workspace without the login takes it up only where the label
     names its source. Otherwise, or without the label, `brood up` must refuse it as it refuses
     a folder.
4. **The base.** Where the Workspace gets the host's login of Claude Code, the host's folder is
   the base.
   - Brood must bind the host's folder writable at the target, as
     [SEC-logins-host-or-none-chosen §3](SEC-logins-host-or-none-chosen.md) says.
   - So the host and each such Workspace share the login, its locks, and `history.jsonl`. A
     renewal anywhere holds everywhere.
   - They share `.claude.json` too. The host shares it only where the host sets
     `CLAUDE_CONFIG_DIR`. Otherwise the host's own lies at `~/.claude.json`, and only the
     Workspaces share the folder's.
   - Brood must never copy `.credentials.json`, nor bind it alone.
   - Under a rootful engine, Brood must withhold the login from a new container whose remote user
     is root. Root there writes the base as the host's root, and the host's user loses what it
     writes.
   - The remote user is the Definition's `remoteUser`, else its `containerUser`. Brood decides
     before the engine pulls the image, so a Definition that names neither counts as root.
   - Such a Workspace keeps its data as clause 8 says. The phase `claude-login-withheld` must say
     why. It must name a `remoteUser` other than root and `brood rebuild <name> --logins host`.
   - The logins label then names no login of Claude Code, so a rebuild without `--logins` keeps
     it withheld.
5. **The places of each use.** Over the base, Brood must bind a subfolder of the Workspace's
   folder, writable, at each place of each use. The subfolder has the place's name.
   - The places are `projects/`, `file-history/`, `sessions/`, `session-env/`, `shell-snapshots/`,
     `plans/`, `tasks/`, `todos/`, `debug/`, and `paste-cache/`.
   - They are also `image-cache/`, `uploads/`, `downloads/`, `dev-mods/`, `cache/`, `backups/`,
     `telemetry/`, `statsig/`, `ide/`, `agent-memory/`, `jobs/`, `daemon/`, and `usage-data/`.
   - They are also `feedback/`, `feedback-bundles/`, `seed-admin/`, and `plugins/`.
   - They are also `rm-guard/`, whose scripts Claude Code runs in place of `rm`, and `state/`.
   - Brood must create each subfolder before it creates a container.
   - Where a place is missing in the host's folder, Brood must create it there first, with the
     mode `0700`, so that the engine creates none.
   - `brood-core` must keep this list in one place.
6. **Read-only over the base.** Over the base, Brood must bind every other entry at the top of
   the host's folder read-only, each at its own name. Only clause 5's places and clause 7's entries
   are not bound so.
   - This covers the user's settings, such as `settings.json`, `CLAUDE.md`, `skills/`, and
     `agents/`.
   - It covers what they name in the folder too, such as hook scripts, a status line script, and
     the files that `CLAUDE.md` imports.
   - It covers an entry that Brood does not know. The phase `claude-data-shared` must name it.
   - At each creation of a container, Brood must read the names of the top-level entries, and
     nothing else.
   - An entry that vanishes between that reading and the engine's create fails the start. The
     failure names it.
   - The folder itself stays writable, so that the locks and the renewal's rename work.
   - Where one of these is missing on the host, Brood must create it there first: the files
     `settings.json`, `CLAUDE.md`, and `keybindings.json`.
   - The same holds for the folders `rules/`, `skills/`, `agents/`, `commands/`, `output-styles/`,
     `workflows/`, and `themes/`.
   - It creates a folder with the mode `0700`, and a file with the mode `0600`.
     `settings.json` holds `{}`, `keybindings.json` holds `{"bindings": []}`, and `CLAUDE.md` is
     empty. Claude Code warns of a `keybindings.json` without that array.
   - `brood up` must refuse where such an entry is a symbolic link, wherever it leads. It refuses
     before the engine pulls, builds, or creates anything. The refusal names the entry.
   - Brood must bind the host's `plugins/` read-only at `/brood/claude-plugins`. Where it is
     missing, Brood must create it first, with the mode `0700`.
   - The same refusal holds where the host's `plugins/` is a symbolic link.
   - Brood must set `CLAUDE_CODE_PLUGIN_SEED_DIR` to that path in the container.
   - Brood must refuse a Definition that mounts at `/brood/claude-plugins`. It must refuse one that
     sets `CLAUDE_CODE_PLUGIN_SEED_DIR` in `containerEnv` or `remoteEnv`.
7. **Shared and writable.** These entries stay in the base, shared and writable, each for its
   reason:
   - `.credentials.json`, the login: each renewal rewrites it by a temp file and a rename.
   - each entry whose name ends in `.lock`: the locks of the login and its renewal.
   - `.claude.json`: it holds the account and the onboarding that the login needs. Claude Code
     rewrites it.
   - `history.jsonl`: Claude Code appends each prompt to it.
   - `.config.json`, where it is there: an older name of `.claude.json`, which Claude Code reads
     in its place.
   - `stats-cache.json`, `.last-cleanup`, and `.last-update-result.json`: Claude Code rewrites them
     at a start or a use.
   - `mcp-needs-auth-cache.json` and `mcp-event-cursors.json`, where they lie at the top: Claude
     Code rewrites them for the MCP servers of the shared `.claude.json`. They hold no command.
   - `remote-settings.json`, `remote-settings-consent.json`, `policy-limits.json`, and its
     `.stamp.json`: Claude Code fetches and rewrites them, and removes them at a sign-out.
   - `brood-core` must keep this list in one place, beside that of clause 5.
8. **Withheld.** Where the login is withheld, Brood must mount the volume `brood-claude-<name>`
   writable at the target. It must mount nothing of the host's folder or of the Workspace's folder.
   - Brood must create the volume before the container, where it is missing, with the label of
     clause 3.
   - So such a Workspace binds no host path for Claude Code. A Git URL's Workspace in a volume
     keeps SELinux ([SEC-selinux-off-and-no-relabel §3](SEC-selinux-off-and-no-relabel.md)).
   - After the start, Brood must give the target to the remote user by `chown -R -h` as root.
     [ARC-git-urls-cloned-by-helper §7](ARC-git-urls-cloned-by-helper.md) does the same for a
     clone.
   - No place of clause 5 lies in the volume. So what such a Workspace writes never reaches a
     later start with the login.
   - Brood must bind nothing of clause 6, and must write no `.claude.json` into the volume.
   - Claude Code then keeps its own `.claude.json` in the volume, and asks for a sign-in.
   - A sign-in in such a Workspace stays in the volume.
9. **Rebuilt.** A rebuild keeps the Workspace's folder and binds it again, as the choice of logins
   of the new container asks.
   - It keeps the volume of clause 8 too, and mounts it again where the login is withheld.
10. **Removed.** Removing a Workspace asks whether to keep its folder.
    - On a terminal, `brood rm <name>` must ask. `--claude-data keep` and `--claude-data remove`
      answer without asking.
    - Elsewhere, without that option, `brood rm` must keep the folder.
    - The API's removal takes `claudeData`, `keep` or `remove`. Without it, the API must keep the
      folder.
    - The web UI's dialog to remove a Workspace must ask, with keeping preset.
    - Brood must remove a folder only after the container is removed. It must follow no symbolic
      link.
    - The answer holds for the Workspace's folder and its volume of clause 8 alike.
11. **Kept folders.** A folder whose Workspace is gone stays until the user removes it.
    - `brood claude-data ls` must list each folder: its name, its source, its Workspace or none, and
      its size.
    - `brood claude-data rm <name>` must remove one whose Workspace is gone.
    - It and the measure of a size must follow no symbolic link.
    - It must refuse one whose Workspace exists.
    - A volume of clause 8 counts as part of its folder. The list measures it with the folder, and
      the removal removes both.
    - `brood claude-data ls` must list a volume whose folder is gone, by its label.
      `brood claude-data rm <name>` must remove it, unless a Workspace of that name exists.
    - A volume of that name without the label is none of Brood's. Brood must neither list nor
      remove it.
    - The API must offer the same list and removal. It measures a size only when asked.
12. **Workspaces from before.** A container from before this layout is refused at its start
    until it is rebuilt.
    - Brood tells it by a mount of the host's Claude Code folder without the label
      `brood.claudeData`.
    - `brood up` must refuse its start before the engine starts it, or pulls, builds, or creates
      anything. The refusal names the Workspace and `brood rebuild <name>`.
    - Its rebuild makes it anew in this layout, with a new, empty data folder.
    - Brood copies nothing of the host's folder into it. The host's copy stays as it is.
13. **Named.** `brood up` and the API's start must name the Workspace's folder in the phase
    `claude-data`. They must say whether the base and the settings come from the host.
14. **Tested.** A ticket must test the base by hand, before it ships, with a real login.
    - A renewal inside a Workspace must reach the host and a second Workspace.
    - A renewal on the host must reach both Workspaces.
    - The plugins the host installed must load in the Workspace from the seed of clause 6.
    - It must find whether Claude Code applies `remote-settings.json` or `policy-limits.json` that a
      Workspace wrote.
    - Claude Code must start and run a turn in a Workspace whose settings files are read-only.
    - Where one of these fails, the outcome must be a revision of this ADR before its acceptance.

**Out of scope:**

- a login of another account than the host's, a profile, and a token in a variable;
- a login the host keeps in the macOS keychain;
- `.claude.json` apart per Workspace, and the user-scope MCP servers in it;
- the project's own `.claude/` folder, which lies in the Workspace folder;
- a quota, an age limit, or a clean-up of the folders beyond `cleanupPeriodDays` of Claude Code;
- moving the folders when `claude.dataFolder` changes;
- the size of each folder in the web UI's settings;
- an entry that a running Workspace swaps for a symbolic link between Brood's check and the
  engine's create of another container.

## Latitude

None.

## Alternatives considered

- **The whole host folder, shared, as before this layout** — every Workspace reads every
  transcript and may change the settings for all. Sessions of several containers collide in
  `sessions/`. It stays as the base, with the places of each use laid over it.
- **One shared file in a folder of each Workspace's own** — the maintainer's first choice. Brood
  would bind the host's `.credentials.json` alone into each Workspace's folder. The evidence points
  to a write by a temp file and a rename, under a lock in the folder. A rename onto a bound file
  fails, and one on the host leaves the Workspace with the old inode. Each folder would hold its
  own lock, so two renewals at once could spend the refresh token. Rejected for these reasons.
- **A copy of the login per Workspace** — a renewal replaces the refresh token. The first
  Workspace that renews makes every other copy invalid, the host's included
  ([env-vars][env]: "A refresh token works once").
- **A long-lived token from `claude setup-token`** — one year, passed as `CLAUDE_CODE_OAUTH_TOKEN`.
  It needs no shared file. The maintainer did not choose it: Brood would hold and pass a secret,
  against [SEC-logins-host-or-none-chosen §10](SEC-logins-host-or-none-chosen.md). The token "can't
  establish Remote Control sessions or fetch claude.ai connectors" ([auth]). Plugins synced from
  claude.ai do not load with it ([plugin loading][load]). It stays the user's own way, through
  `containerEnv`, where [SEC-logins-host-or-none-chosen](SEC-logins-host-or-none-chosen.md) lets it.
- **A Brood-made folder that holds only the login** — Claude Code has no variable for the path of
  `.credentials.json` alone ([env]). A symbolic link does not survive a write by rename.
- **`.claude.json` and `history.jsonl` per Workspace too** — both lie at the top of the folder, as
  files. A bind of a single file breaks a write by rename, as the login's does. `.claude.json` also
  holds the account and onboarding, which the base needs shared.
- **Data per project instead of per Workspace** — two Workspaces of one repository, such as a
  ticket checkout `<repo>--<ticket>`, would share `sessions/` and collide again. The slug of
  `projects/` already differs by path, so the transcripts gain nothing.
- **Everything per Workspace, the settings included** — a change of a setting, a skill, or a plugin
  would have to be made in each Workspace. The maintainer wants one place.
- **The host's `plugins/` read-only in place** — simpler, one bind fewer. But Claude Code writes in
  `plugins/` at each start, and a plugin's data folder would fail to come into being. The seed
  folder is the upstream way to read plugins without writing them.
- **Removing kept folders always, or keeping them always** — the first loses the transcripts and
  auto memory of a container the user only meant to recreate. The second lets the folders grow
  without a word. Asking costs one question.
- **Copy the Workspace's own folder of `projects/` on the rebuild of an old Workspace** — the
  overlay hides the host's `projects/`, so its conversations leave G-35's list after the rebuild.
  A copy of the one folder of its path would keep them. Rejected: the maintainer decided on
  2026-12-22 that the Workspaces of an older Brood need not work on. The conversations are not
  lost; they stay in the host's folder, where the host's Claude Code still reaches them. The copy
  would need code that reads the shared `projects/` and derives the slug of a path, the mixing
  this change ends.
- **The subfolder `config` of the Workspace's folder, where the login is withheld** — a bind of a
  host path. Under SELinux every Workspace would run with `label=disable`, the Git URL's in a
  volume included. Under a rootless engine its remote user, who gets no host IDs there, could not
  write the folder of mode `0700`. Rejected on the review of 2026-12-23: a volume keeps both.
- **Copy the whole host `projects/` on that rebuild** — that is the shared history the change ends.
  It would give a Workspace every other project's transcripts.

## Sources / Prior art

- Anthropic, *Authentication*, credential management, precedence, and `claude setup-token`:
  [auth]. Verified: `.credentials.json` in the configuration folder with the mode `0600` on Linux;
  `CLAUDE_CONFIG_DIR` moves it; the one-year token and its limits.
- Anthropic, *Environment variables*: [env]. Verified: `CLAUDE_CONFIG_DIR` holds "all settings,
  session history, and plugins"; `CLAUDE_CODE_OAUTH_REFRESH_TOKEN` "works once";
  `CLAUDE_CODE_PLUGIN_SEED_DIR` and `CLAUDE_CODE_PLUGIN_CACHE_DIR`. No variable for the path of the
  credentials alone was found.
- Anthropic, *Explore the .claude directory*: [dir]. Verified: the list of the user's files, the
  application data and its clean-up by `cleanupPeriodDays`, the files to keep, the warning about
  shared `sessions/`, and that `.claude.json` moves into `CLAUDE_CONFIG_DIR`.
- Anthropic, *Settings*: [settings]. Verified: `/config` writes `settings.json` and `.claude.json`;
  "If you can't write to that file … the change applies to the current session and is gone in the
  next one"; settings files reload when they change.
- Anthropic, *Development containers*: [devc]. A volume per container, `${devcontainerId}` in its
  name, isolates state per project.
- Anthropic, *Manage plugins for your organization*, seed containers: [org]. *Plugin loading*:
  [load].
- The strings of Claude Code 2.1.352's binary on this host, read for the words above only. Not
  verified: that it renews by rename, and where it keeps its two locks.
- The host's Claude Code folder, by the names, sizes, inodes, and times of its entries alone. It
  holds `telemetry/`, `ide/`, `downloads/`, `.last-cleanup`, and `.last-update-result.json`,
  which the documentation does not list. That Claude Code rewrites the last two is not verified.
  No login file was read.

[auth]: https://code.claude.com/docs/en/authentication
[env]: https://code.claude.com/docs/en/env-vars
[dir]: https://code.claude.com/docs/en/claude-directory
[settings]: https://code.claude.com/docs/en/settings
[devc]: https://code.claude.com/docs/en/devcontainer
[org]: https://code.claude.com/docs/en/plugins/org
[load]: https://code.claude.com/docs/en/plugins/loading

## Consequences

- Positive: a Workspace reads only its own transcripts, file history, plans, and memory. A
  Workspace of a Git URL learns nothing of other projects' transcripts.
- Positive: one sign-in or renewal holds for the host and each Workspace with the login, under one
  lock.
- Positive: a process in a Workspace can no longer change the user's settings, hooks, skills, or
  plugins for the host and the others. Neither can it change a hook script, a status line script,
  or a file that `CLAUDE.md` imports, where it lies in the host's folder.
- Positive: `claude agents --json` sees the sessions of its own Workspace alone, so G-35's states
  come right.
- Positive: the data lies on the disk the user names, and its size can be listed and removed.
- Positive: a Workspace without the login binds no host path for Claude Code. A Git URL's
  Workspace in a volume keeps the engine's SELinux separation. Its remote user can write the
  target under a rootless engine too.
- Negative: `.claude.json` stays shared and writable. A Workspace may add a user-scope MCP server,
  a command that every Workspace with the login then runs. The host's `claude` runs it too, where
  the host sets `CLAUDE_CONFIG_DIR`. It may also
  change another project's entry, its trust and its MCP servers. The maintainer accepted this, and
  this ADR names it. Whoever does not want it turns Claude Code's login off for that Workspace. A
  later ADR may close it, should Claude Code offer a path for the login alone.
- Negative: `remote-settings.json` and `policy-limits.json` stay in the shared base. Should Claude
  Code apply their cached copies, a Workspace could plant managed settings for the host. Clause
  14's run found that Claude Code 2.1.352 did not apply a written `remote-settings.json`.
  `policy-limits.json` stays unverified.
- Negative: `history.jsonl` stays shared. Each Workspace's prompts, with their project paths, are
  read by the host and every other Workspace with the login. A Workspace may also write prompts
  into it, which the host's up-arrow then offers.
- Negative: a Workspace may hold a shared `*.lock`, and so stall every renewal of the login.
- Negative: an entry that a later version of Claude Code must write at the top of its folder is
  bound read-only there. Its writes fail in a Workspace until `brood-core` knows it. The phase
  `claude-data-shared` names it at each start.
- Negative: a Workspace may still create a new entry at the top of the shared folder. Claude Code
  reads some names there by itself, such as `.config.json`, which then takes the place of
  `.claude.json`. A later start binds such an entry read-only, and the phase `claude-data-shared`
  names it.
- Negative: a Workspace can put a symbolic link at the top of the shared folder. Every later new
  container with the login is then refused until the user removes the link. A link that the user
  keeps there, such as a `settings.json` of a dotfiles repository, refuses the start too.
- Negative: a temp file of Claude Code that vanishes between Brood's reading and the engine's
  create fails that start. The user starts again.
- Negative: a script that the settings name outside the host's folder stays as writable as the
  Workspace's mounts make it.
- Negative: Brood creates the places of clause 5 and the entries of clause 6 in the host's folder,
  where they are missing.
- Negative: each Workspace from before this layout must be rebuilt once before it starts again.
  Its conversations stay in the host's folder; the new data folder starts empty.
- Negative: the record of clause 3 and `brood claude-data ls` keep a list beside the engine.
  [ARC-record-labels-in-one-module §3](ARC-record-labels-in-one-module.md) bans a list of
  Workspaces outside the engine. The record lists folders of data, not Workspaces.
  `ls` takes each folder's Workspace from the engine's labels.
- Negative: `/config`, `/model` saved as default, `claude plugin install`, `/keybindings`,
  `/memory`, and `#` edits of the user's `CLAUDE.md` fail to save in a Workspace. The change
  holds for that session only.
- Negative: a change on the host that rewrites a bound file by rename reaches a running Workspace
  only at its next start. Claude Code and most editors write so.
- Negative: under a rootful engine, a Workspace whose Definition names no `remoteUser` and no
  `containerUser` gets no login of Claude Code, even where its image runs as another user. Its
  Definition must name the user.
- Negative: clause 4 decides by the remote user alone. Under a rootful engine, a process that runs
  as root in a Workspace with the login, such as one by `sudo`, still writes the base as the host's
  root.
- Negative: a Workspace without the login starts blank and asks for a sign-in and its onboarding.
- Negative: the data of a Workspace without the login lies in the engine, not in the data folder.
  A user who looks for it on the host finds the record and an empty folder.
- Negative: a folder of the same name and another source refuses the start until the user removes
  it.
- Follow-ups:
  - the size of each folder in the web UI's settings;
  - `.claude.json` and `history.jsonl` apart per Workspace, should Claude Code offer a way;
  - an upstream request to Anthropic for a variable that names the credentials file and its
    locks.

## Enforcement

These tests cite this ADR with a `Verifies:` marker:

- the module of tests in `crates/brood-core/src/claude_data.rs`, for clauses 1 to 9, 11, and 12;
- the module of tests in `crates/brood-core/src/removal.rs`, for clauses 10 and 11;
- the module of tests in `crates/brood-core/src/own_volume.rs`, for the volume of clauses 3 and 8;
- in `crates/brood-core/src/rebuild.rs`,
  `a_rebuild_without_options_keeps_each_choice_of_the_old_container`,
  `a_login_withheld_from_root_comes_back_by_a_rebuild_with_logins_host`, and
  `a_rebuild_that_newly_withholds_the_login_makes_claudes_volume_before_the_trial`;
- in `crates/brood-core/src/workspace.rs`,
  `a_data_folder_the_setting_moved_is_named_at_each_start_from_every_source`,
  `each_start_says_and_calls_the_engine_in_one_order_per_source`,
  `a_start_whose_claude_data_is_refused_says_first_what_the_definition_asks_unacted`,
  `reconcile_returns_what_an_existing_container_keeps_per_source`, and
  `a_start_names_each_kept_choice_it_asks_and_the_container_lacks`;
- in `crates/brood-cli/src/main.rs`,
  `a_removal_keeps_claude_codes_data_unless_the_option_or_the_terminals_answer_says_remove`;
- the engine tests in `crates/brood-cli/tests/claude.rs`
  `a_write_by_rename_in_projects_lies_in_the_workspaces_folder_and_the_settings_stay_read_only`,
  `a_removal_keeps_claude_codes_data_off_a_terminal_and_claude_data_lists_and_removes_it`, and
  `a_removal_whose_data_cannot_be_removed_ends_non_zero_and_says_what_is_gone`;
- in `crates/brood-api/tests/api.rs`,
  `a_removal_keeps_the_data_of_claude_code_unless_asked_to_remove_it`,
  `a_removal_whose_data_cannot_be_removed_answers_500_with_what_is_gone`, and
  `the_folders_of_claude_codes_data_are_listed_and_one_whose_workspace_is_gone_removed`;
- the page tests in `crates/brood-api/tests/page/mod.rs`
  `the_settings_show_each_topic_in_a_section_of_its_own_with_only_its_keys` and
  `the_dialog_to_remove_asks_about_claude_codes_data_and_keeps_it_at_first`.

Between them, they check these:

- A unit test of `brood-core` refuses each `claude.dataFolder` of clause 1: a relative path, the
  home, the host's Claude Code folder, and a folder `brood`.
- A unit test finds the default under `$XDG_DATA_HOME`, and under `~/.local/share` without it.
- A unit test of the mounts with the login finds the host's folder bound writable at the target.
  It finds a writable bind of the Workspace's folder at each place of clause 5.
- A unit test finds each top-level entry of the host's folder bound read-only, an unknown one
  included. It finds no such bind of clause 5's places or clause 7's entries.
- A unit test finds `CLAUDE_CODE_PLUGIN_SEED_DIR` set to the read-only bind of the host's
  `plugins/`. It refuses a Definition that mounts there or sets that variable.
- A unit test without the login finds no bind from the host's folder.
- A unit test finds no bind of `.credentials.json` alone, with the login or without it.
- A unit test names an unknown entry of the host's folder in the phase `claude-data-shared`. It
  names no known one.
- A test of `brood-core` reads no host file named `.credentials.json`. It runs with a file that
  cannot be read.
- A unit test refuses a folder whose `<name>.brood-source` names another source. It takes up one
  that names the same, and names it in the phase `claude-data-kept`.
- A unit test finds the record beside the folder, and no bind that reaches it.
- A unit test creates each missing entry of clause 6 on the host, with its mode, before it binds
  it. It creates a missing `plugins/` too.
- A unit test refuses an entry bound read-only that is a symbolic link. It refuses before the
  engine pulls, builds, or creates anything. It refuses one that leads into the host's folder too,
  and such a `plugins/`.
- A unit test creates each missing place of clause 5 in the host's folder, with the mode `0700`.
- A test of `brood claude-data rm` and of the size follows no symbolic link out of the folder.
- A unit test without the login finds the volume `brood-claude-<name>` mounted at the target. It
  finds no bind of a host path for Claude Code, and no place of clause 5.
- A unit test without the login finds the volume created before the container, and the target
  given to the remote user after the start.
- A unit test of a Git URL's Workspace in a volume without the login finds no `label=disable`
  ([SEC-selinux-off-and-no-relabel §3](SEC-selinux-off-and-no-relabel.md)).
- A test of the removal with `remove` removes the volume too; with `keep`, it stays.
- A unit test creates the volume with its source. It refuses one of another source, or without the
  label, before the engine pulls, builds, or creates anything, and names one of the same.
- A unit test lists a volume whose folder is gone by its label, and removes it.
- A unit test under a rootful engine withholds the login where the remote user is root, or where
  neither user key names one. It names that in the phase `claude-login-withheld`. It gives the
  login to a `remoteUser` other than root, and to root under a rootless engine.
- A unit test finds `keybindings.json` created with `{"bindings": []}`.
- A unit test finds the phase `claude-data` with the folder, and whether the base and the
  settings come from the host.
- A test of `brood claude-data ls` lists a kept folder with its source and no Workspace, and one
  in use with its Workspace.
- A test of the CLI keeps the folder on `brood rm` without a terminal and without the option. It
  removes it with `--claude-data remove`.
- A test of the API keeps the folder without `claudeData`, and removes it with `remove`.
- A test of `brood claude-data rm` refuses a folder whose Workspace exists.
- A unit test refuses the start of a container with a mount of the host's Claude Code folder and
  without the label `brood.claudeData`. It names `brood rebuild`.
- A unit test of the rebuild of such a container copies nothing into its new data folder.
- An integration test with an engine writes a file by rename in `projects/` inside a Workspace. It
  finds the file in the Workspace's folder and not in the host's.

**Clause 14 by hand:** its renewals need a real login, which no test of CI may hold. Every other
clause is decided by the tests above, which cite this ADR. The ticket runs the renewals by hand on
a host. It compares the inode and the change time of the host's `.credentials.json`, and reads no
content. It records the outcome and the version of Claude Code in this ADR's revision.

**Clause 14's run, 2026-12-23:** ticket 01 ran the checks on a Fedora host. The engine was Docker
Engine 29.10.2, rootful, with SELinux. Brood was 0.8.0, built from the branch of tickets 12 to 15
with its server. Claude Code was 2.1.352. The host has no Claude Code of its own. Claude Code in
a Dev Container that binds the host's folder whole stood in for it. The Workspaces ran the image
`mcr.microsoft.com/devcontainers/base:bookworm`, with the remote user `vscode`.

- The layout: passed. Each place came from the Workspace's folder, writable. The base was
  writable, every other entry and the seed read-only. The label and both variables were set. The
  phase `claude-data-shared` named the unknown entries.
- A renewal inside a Workspace, and one on the host: not run. No natural renewal came in the
  session, and the inode and change time of `.credentials.json` stayed the same. The maintainer
  accepted this ADR on 2026-12-23 without these two checks. The backlog entry
  `claude-login-renewals-unchecked` keeps them, and the check of `policy-limits.json`.
- A turn with read-only settings: passed, as `vscode` and as root.
- Plugins from the seed: passed. A hook that only a plugin's `hooks.json` names ran, and the
  Workspace's own `plugins/` held no `cache/`. Claude Code wrote its own files of plugins there.
  `claude plugin list` does not list the seed's plugins.
- `remote-settings.json` that a Workspace wrote: Claude Code outside the Workspace did not apply
  it. Its `/status` named the user's and the project's settings as the only sources. The file was
  then removed. `policy-limits.json` was not checked.
- Writes to the read-only entries: refused, each of the twelve. The host's folder holds no hook
  or status line script.
- Found: a remote user root under the rootful engine wrote the base as the host's root.
  `.claude.json` became root's, with the mode `0600`. Clause 4 now withholds the login there.
- Found: Brood created `keybindings.json` as `{}`, and Claude Code warned of the missing
  `bindings` array. Clause 6 now names that content.
- Found: a hook of the user's settings that calls a program outside the host's folder fails in a
  Workspace without that program. It does no harm.
