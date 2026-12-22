# Ticket: removing a Workspace asks whether to keep its Claude Code data, and kept folders are listed and removed

## What to build

- `brood rm <name>` asks on a terminal whether to keep the Workspace's folder of Claude Code's
  data; `--claude-data keep` and `--claude-data remove` answer without asking; elsewhere it keeps
  the folder. The API's removal takes `claudeData`, `keep` or `remove`, and keeps without it. The
  web UI's dialog asks, with keeping preset. A folder goes only after its container is gone,
  following no symbolic link.
- `brood claude-data ls` lists each folder with its name, source, Workspace or none, and size;
  `brood claude-data rm <name>` removes one whose Workspace is gone, and refuses one whose
  Workspace exists. The API offers the same, and measures a size only when asked.

## Acceptance criteria

- [ ] Given `brood rm <name>` without a terminal and without the option, when it runs, then the
      container goes and the folder stays; with `--claude-data remove`, both go, the folder after
      the container (OPS-claude-data-kept-per-workspace §10).
- [ ] Given a terminal, when `brood rm <name>` runs without the option, then it asks, and keeps on
      an empty answer (OPS-claude-data-kept-per-workspace §10).
- [ ] Given the API's removal without `claudeData`, when it runs, then the folder stays; with
      `remove`, it goes; G-14's question about running Sessions stays as it is
      (OPS-claude-data-kept-per-workspace §10).
- [ ] Given the web UI's dialog to remove a Workspace, when it opens, then it asks about the data
      with keeping preset, and sends the answer (OPS-claude-data-kept-per-workspace §10).
- [ ] Given a kept folder and one in use, when `brood claude-data ls` runs, then the kept one shows
      its source and no Workspace, the other its Workspace, each with its size
      (OPS-claude-data-kept-per-workspace §11).
- [ ] Given a folder whose Workspace exists, when `brood claude-data rm <name>` runs, then it is
      refused; where the Workspace is gone, the folder and its record go
      (OPS-claude-data-kept-per-workspace §3, §11).
- [ ] Given a symbolic link in a folder that leads out of it, when the folder is removed or
      measured, then nothing outside is removed or counted
      (OPS-claude-data-kept-per-workspace §10, §11).
- [ ] Given the API's list, when it is asked without the size, then it measures nothing
      (OPS-claude-data-kept-per-workspace §11).
- [ ] Each test carries `Verifies: OPS-claude-data-kept-per-workspace`; the handbook's table of
      commands names `brood claude-data`, and *Remove a Workspace* names the question;
      `crates/brood-cli/tests/handbook.rs` passes.

## Read first

- Touches: the module of Claude Code's data that ticket 12 made, `crates/brood-cli/src/main.rs`
  (`rm`, a new command), `crates/brood-api/src/containers.rs` (`remove`),
  `crates/brood-api/src/lib.rs`, `crates/brood-api/web/app.js` (the dialog to remove),
  `crates/brood-api/tests/api.rs`, `crates/brood-api/tests/page/mod.rs`,
  `crates/brood-cli/tests/handbook.rs`, `docs/HANDBOOK.md` (*Remove a Workspace*, the table of
  commands), `docs/API.md`, `docs/ARCHITECTURE.md`.
- OPS-claude-data-kept-per-workspace §3, §10, §11, and *Consequences* on the record beside the
  engine; ARC-workspaces-recorded-as-container-labels §3; API-container-storage-measured-on-demand
  for a size measured when asked.
- Glossary: *Workspace*, *Session*.
- Golden path: `a_removal_refuses_while_sessions_run_and_goes_on_with_force` in
  `crates/brood-api/tests/api.rs`; `rm` in `crates/brood-cli/src/main.rs` for the question on a
  terminal.
- Seam: the API's tests, the CLI's tests of `brood-cli`, and the page tests.

## Blocked by

- docs/plan/home-gh-git/12-claude-data-with-login.md

## Mode

with the human: it removes the user's transcripts and memory on the host, which no revert brings
back, so a wrong result costs more than one revert (NUC-large-work-is-planned §10). Stop: when the
criteria pass, or after three failed attempts at one.
