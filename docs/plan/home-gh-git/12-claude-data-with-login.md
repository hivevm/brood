# Ticket: a Workspace with Claude Code's login shares the host's folder as its base, keeps each use's data in a folder of its own, and reads the rest read-only

## What to build

The tracer of OPS-claude-data-kept-per-workspace, for a Workspace that gets Claude Code's login.

- The setting `claude.dataFolder` names the folder of the Workspaces' folders; unset, it is
  `brood/claude` under the host user's data folder. The CLI and the API set it, and refuse the
  values of OPS-claude-data-kept-per-workspace §1.
- `brood up` creates `<data folder>/<name>` with the mode `0700`, writes the record
  `<name>.brood-source` beside it, and labels the container `brood.claudeData`. A folder whose
  record names another source refuses the start; one that names the same is taken up and named.
- Brood binds the host's folder writable at the target as the base. Over it, it binds a subfolder of
  the Workspace's folder, writable, at each place of each use
  (OPS-claude-data-kept-per-workspace §5), and every other top-level entry of the host's folder
  read-only, but the shared entries of OPS-claude-data-kept-per-workspace §7. It creates the user's
  missing settings and places first, refuses every symbolic link at the top of the host's folder,
  wherever it leads, binds
  the host's `plugins/` read-only at `/brood/claude-plugins`, and sets
  `CLAUDE_CODE_PLUGIN_SEED_DIR`.
- The phases `claude-data` and `claude-data-shared` say what it did.

The withheld login, the rebuild, and the containers from before follow in ticket 13; the removal
and the kept folders in ticket 14. The data folder that `claude.dataFolder` names joins the
folders that ticket 03 refuses as a mount and as a Workspace folder.

## Acceptance criteria

- [ ] Given `claude.dataFolder` that is relative, the home or holds it, is in or holds the host's
      folder of Claude Code or `gh`, or a folder `brood` of configuration, cache, or state, when it
      is set, then it is refused; unset, it is under `$XDG_DATA_HOME`, else `~/.local/share`
      (OPS-claude-data-kept-per-workspace §1).
- [ ] Given a Definition that mounts the data folder, a folder in it, or one that holds it, or a
      Workspace folder in or around it, when it starts, then it is refused
      (SEC-home-mounted-by-named-folders §3, §4).
- [ ] Given a new Workspace, when it starts, then its folder exists with `0700`, the record lies
      beside it naming the source without a password, no bind reaches the record, and the label
      `brood.claudeData` names the folder (OPS-claude-data-kept-per-workspace §2, §3).
- [ ] Given a folder of that name whose record names another source, when it starts, then it is
      refused before the engine, naming the folder, both sources, and `brood claude-data rm <name>`;
      where it names the same, the phase `claude-data-kept` names it
      (OPS-claude-data-kept-per-workspace §3).
- [ ] Given the login, when the container is created, then the host's folder is bound writable at
      the target, a writable bind of the Workspace's subfolder lies at each place of
      OPS-claude-data-kept-per-workspace §5, and each other top-level entry, an unknown one
      included, is bound read-only; no place of OPS-claude-data-kept-per-workspace §5 and no entry
      of OPS-claude-data-kept-per-workspace §7 is bound read-only, and `.credentials.json` is never
      bound alone or copied (OPS-claude-data-kept-per-workspace §4, §5, §6, §7).
- [ ] Given a host without `settings.json`, `CLAUDE.md`, `keybindings.json`, a folder of
      OPS-claude-data-kept-per-workspace §6, or `plugins/`, when it starts, then each is created
      first with its mode and content (OPS-claude-data-kept-per-workspace §6).
- [ ] Given a host folder without a place of OPS-claude-data-kept-per-workspace §5, `rm-guard/`
      and `state/` among them, when a container is created, then Brood has created each there
      first with the mode `0700`, and the engine creates none
      (OPS-claude-data-kept-per-workspace §5).
- [ ] Given a symbolic link at the top of the host's folder, whether it leads into the folder, out
      of it, to `projects`, or to `/`, or a `plugins/` that is one, when a Workspace with the login
      starts, then it is refused before the engine, naming the entry
      (OPS-claude-data-kept-per-workspace §6).
- [ ] Given `.config.json`, `mcp-needs-auth-cache.json`, or `mcp-event-cursors.json` at the top of
      the host's folder, when a container is created, then each stays shared and writable in the
      base, and none is named in `claude-data-shared` (OPS-claude-data-kept-per-workspace §7).
- [ ] Given an entry that vanishes between Brood's reading of the names and the engine's create,
      when the start runs, then it fails and names the entry
      (OPS-claude-data-kept-per-workspace §6).
- [ ] Given the container, when it is created, then `CLAUDE_CODE_PLUGIN_SEED_DIR` is
      `/brood/claude-plugins`, a read-only bind of the host's `plugins/`; a Definition that mounts
      there or sets that variable is refused (OPS-claude-data-kept-per-workspace §6).
- [ ] Given an unknown top-level entry, when it starts, then `claude-data-shared` names it and no
      known one; the phase `claude-data` names the folder and that the base and the settings come
      from the host (OPS-claude-data-kept-per-workspace §6, §13).
- [ ] Given Brood's reading of the host's folder, when it runs with a `.credentials.json` that
      cannot be read, then it reads only names and starts (OPS-claude-data-kept-per-workspace §6;
      SEC-logins-given-from-host §10).
- [ ] Given a Workspace, when a process writes a file by rename in `projects/`, then the file lies
      in the Workspace's folder and not in the host's; an engine test decides it (*Enforcement*).
- [ ] Given SEC-home-mounted-by-named-folders §4 and §5, when such a container starts again, then
      it starts.
- [ ] Each test carries `Verifies: OPS-claude-data-kept-per-workspace`, and its status line flips
      with this ticket: the maintainer accepted it on 2026-12-22, as ticket 01 left it; the
      handbook's *Claude Code in a Workspace* tells the layout.

## Read first

- Touches: a new module of `crates/brood-core/src/` for Claude Code's data,
  `crates/brood-core/src/claude.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-core/src/settings.rs`, `crates/brood-core/src/lib.rs`,
  `crates/brood-core/src/home.rs` (`Held`, whose list of Brood's own mounts takes the new ones),
  `crates/brood-api/src/settings.rs`, `crates/brood-api/src/lib.rs`, `crates/brood-api/web/app.js`
  (the labels of the new phases), `crates/brood-cli/tests/claude.rs`, `docs/HANDBOOK.md` (*Agentic
  work*), `docs/ARCHITECTURE.md` (the modules, step 3 of `brood up <folder>`, the labels).
- OPS-claude-data-kept-per-workspace §1, §2, §3, §4, §5, §6, §7, §13, and the revision of ticket 01;
  SEC-logins-given-from-host §3, §4, §10; SEC-home-mounted-by-named-folders §3, §4;
  ARC-workspaces-recorded-as-container-labels §3 for the record beside the folder.
- Glossary: *Workspace*, *Login*, *Conversation*.
- Golden path: the record `clones.json` of `crates/brood-core/src/clones.rs`;
  `the_hosts_login_takes_the_place_of_the_definitions_mount_and_names_it` in `claude.rs`;
  `claude_runs_with_the_hosts_logins_in_every_workspace` in `crates/brood-cli/tests/claude.rs`.
- Seam: unit tests of `brood-core` with a stand-in host folder over the fake Backend; one engine
  test.

## Blocked by

- docs/plan/home-gh-git/01-verify-claude-base-by-hand.md
- docs/plan/home-gh-git/03-home-mounts-refused.md
- docs/plan/home-gh-git/05-logins-without-profiles.md

## Mode

with the human: it binds the host's Claude Code folder with the login into every Workspace, a
mount of credentials (OPS-agents-work-tickets-in-parallel §6). Stop: when the criteria pass, or
after three failed attempts at one, or where a place or entry that Claude Code writes is found to
be bound read-only; that is a revision of the ADR, with the maintainer.
