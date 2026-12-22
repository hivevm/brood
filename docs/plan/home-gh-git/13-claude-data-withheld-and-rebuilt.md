# Ticket: a Workspace without Claude Code's login keeps its own configuration, a rebuild keeps the data, and a Workspace from before is refused until its rebuild moves it with its conversations

## What to build

- Where Claude Code's login is withheld, Brood binds the subfolder `config` of the Workspace's
  folder writable at the target, and nothing of the host's folder. Claude Code keeps its own
  `.claude.json` there and asks for a sign-in, which stays there.
- A rebuild keeps the Workspace's folder and binds it again, as the new container's choice of
  logins asks.
- A container from before has an older Brood's mount of Claude Code's whole folder. Brood tells it
  by a mount of the host's Claude Code folder without the label `brood.claudeData`, and refuses
  its start, from any source, until it is rebuilt. So each such Workspace is rebuilt once. Its
  rebuild moves it to the layout, and copies the host's `projects/-workspaces-<name>` into the
  new folder's `projects/` where the new folder has none, and nothing else. The phase
  `claude-data-moved` says what was copied.

## Acceptance criteria

- [ ] Given Claude Code's login withheld, when the container is created, then `config` is bound
      writable at the target with `CLAUDE_CONFIG_DIR` naming it, no bind comes from the host's
      folder, no place of OPS-claude-data-kept-per-workspace §5 lies in `config`, nothing of
      OPS-claude-data-kept-per-workspace §6 is bound, and Brood writes no `.claude.json`
      (OPS-claude-data-kept-per-workspace §8; SEC-logins-given-from-host §4).
- [ ] Given that, when the phase `claude-data` is shown, then it says that neither the base nor the
      settings come from the host (OPS-claude-data-kept-per-workspace §13).
- [ ] Given a Workspace with the login, when it is rebuilt with `--logins host:gh`, then its folder
      is kept and bound as for a withheld login; rebuilt again with `host`, its data of each use is
      bound again (OPS-claude-data-kept-per-workspace §9).
- [ ] Given a container without `brood.claudeData` and a host `projects/-workspaces-<name>`, when it
      is rebuilt, then the new folder's `projects/` holds a copy of it alone, the host's copy is
      unchanged, and `claude-data-moved` names it; where the new folder has a `projects/` already,
      nothing is copied (OPS-claude-data-kept-per-workspace §12).
- [ ] Given such a container, when `brood up` or the API starts it by any source, then the start
      is refused before the engine starts it or anything runs in it, naming the Workspace and
      `brood rebuild <name>`
      (OPS-claude-data-kept-per-workspace §12; SEC-home-mounted-by-named-folders §4, §5).
- [ ] Given a container that ticket 12's layout made, with the label `brood.claudeData`, when it
      starts again, then it starts (SEC-home-mounted-by-named-folders §4).
- [ ] Given a moved Workspace, when its conversations are listed, then those of its folder from
      before are there (G-36).
- [ ] Each test carries `Verifies: OPS-claude-data-kept-per-workspace`; the handbook's *Rebuild a
      Workspace* names the move.

## Read first

- Touches: the module of Claude Code's data that ticket 12 made, `crates/brood-core/src/claude.rs`,
  `crates/brood-core/src/home.rs` (`Held`, which no longer lets Claude Code's whole folder pass),
  `crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-api/web/app.js` (the label of the phase), `docs/HANDBOOK.md`,
  `docs/ARCHITECTURE.md`.
- OPS-claude-data-kept-per-workspace §8, §9, §12, §13; SEC-logins-given-from-host §4, §5;
  API-workspace-rebuilt-from-its-definition; API-conversations-listed-by-transcript.
- The refusal of a container from before that ticket 04 made for `gh`'s whole folder; this
  ticket adds Claude Code's whole folder to it, told by its source and the missing label.
- Glossary: *Conversation*, *Workspace*, *Login*.
- Golden path: `the_logins_carry_over_and_an_option_wins` and
  `the_display_carries_over_and_its_lack_is_named` in `rebuild.rs`.
- Seam: unit tests of `brood-core` over the fake Backend; one API test for the conversations of a
  moved Workspace, as `crates/brood-api/tests/api.rs` lists them.

## Blocked by

- docs/plan/home-gh-git/12-claude-data-with-login.md
- docs/plan/home-gh-git/04-existing-containers-and-curl.md

## Mode

with the human: it decides what of the host's Claude Code folder, with its login, a rebuilt
Workspace gets (OPS-agents-work-tickets-in-parallel §6). Stop: when the criteria pass, or after
three failed attempts at one.
