# Ticket: the host's folders from HOME and the XDG variables are worked out once

## What to build

The folders of the host that Brood reads from `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, and
`XDG_STATE_HOME` are worked out in about nine places: `settings.rs`, `claude_data.rs` (twice),
`home.rs` (twice), `git_config.rs`, `display.rs`, `socket.rs`, `claude.rs` (`Login::host_folder`
and `candidate_folders`), `host_copy.rs`, and `workspace.rs` (`current_file_in`). Their rules
differ. `display.rs` takes a relative `HOME` and names a relative folder. `home.rs` works out the
default data folder again.

One module of `brood-core` works out each folder by the rule of
SEC-home-reached-by-named-folders §2, a relative variable counted as unset, and every caller uses
it.

Evidence: 58b40c69 ("count a relative HOME as unset"), and the deleted backlog entry on curl taken
under a relative home.

## Acceptance criteria

- [ ] Given a relative or empty `HOME` or XDG variable, when any caller asks for its folder, then
      it gets none, by one table of cases at the module's seam.
- [ ] Given the existing tests, when the change lands, then they pass unchanged, or each changed
      test names the place whose rule differed.

## Read first

- Touches: `crates/brood-core/src/` (the modules named above)
- SEC-home-reached-by-named-folders §2, API-settings-file-with-program-keys

## Blocked by

- None (can start immediately)

## Mode

with the human: the display's folder under a relative `HOME` changes, which a user may meet.
