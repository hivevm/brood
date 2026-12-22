# Ticket: the settings `logins.claude` and `logins.gh` replace `logins.default`, and `gh`'s login follows a GitHub remote

## What to build

Two settings give a local folder's new Workspace its default: `logins.claude`, `on` or `off`,
`on` when unset; and `logins.gh`, `auto`, `on`, or `off`, `auto` when unset. With `auto`, the
Workspace gets `gh`'s login where its folder's repository has a GitHub remote, and the phase
`logins-by-remote` names the remote it found, or that it found none. A Git URL gets no login by
either key.

The CLI and the API set them. An older `logins.default` is read where neither key stands, and
the first write of either key writes both and removes it. The web UI's sections follow in
ticket 08.

## Acceptance criteria

- [ ] Given an empty settings file, when `brood settings` lists, then `logins.claude` is `on` and
      `logins.gh` is `auto`, and `logins.default` is not listed (SEC-logins-given-from-host §7,
      API-settings-file-with-program-keys §2).
- [ ] Given a local folder whose repository has a remote of `https://github.com/…`,
      `ssh://git@github.com/…`, or `git@GitHub.com:…`, in `url` or `pushurl`, when it starts
      without a choice, then it gets `gh`'s login, and `logins-by-remote` names that remote
      (SEC-logins-given-from-host §18).
- [ ] Given a remote of another host, a folder in no repository, unreadable remotes, or a GitHub
      URL that only an `insteadOf` makes, when it starts with `auto`, then it gets no `gh` login,
      and `logins-by-remote` says that none was found (SEC-logins-given-from-host §18).
- [ ] Given a repository whose configuration names hooks or programs, such as `core.fsmonitor`,
      when Brood reads its remotes, then it runs none of them (SEC-logins-given-from-host §18).
- [ ] Given `logins.claude` `on`, `logins.gh` `on`, and a GitHub Git URL, when it starts without a
      choice, then the request holds no login (API-settings-file-with-program-keys §4).
- [ ] Given a file with `logins.default: "host:claude"` and neither new key, when it is read, then
      `logins.claude` is `on` and `logins.gh` `off`, each listed as coming from `logins.default`,
      no key named unknown; a profile in it reads as `off` (SEC-logins-given-from-host §7;
      API-settings-file-with-program-keys §6, §7).
- [ ] Given that file, when `brood settings logins.gh on` runs, then the file holds both new keys
      and no `logins.default`, and every other key as it was (SEC-logins-given-from-host §7).
- [ ] Given `brood settings logins.default host` or a `PATCH` of `logins.default`, when it runs,
      then it is refused, the API with status 400, and the file is unchanged
      (API-settings-file-with-program-keys §7, §8).
- [ ] Given a change of `logins.claude`, when it is written, then `logins.gh` is as it was, and the
      other way round (SEC-logins-given-from-host §12).
- [ ] The tests that set `logins.default`, which API-settings-file-with-program-keys lists under
      *These tests change*, set the new keys; the handbook's *Settings* lists them.

## Read first

- Touches: `crates/brood-core/src/settings.rs`, `crates/brood-core/src/workspace.rs` (the default
  of a local folder, the phase), `crates/brood-core/src/git.rs` (if the reading of remotes goes
  there), `crates/brood-api/src/settings.rs`, `crates/brood-api/src/lib.rs`
  (`usual-logins`), `crates/brood-cli/src/main.rs`, `crates/brood-cli/tests/settings.rs`,
  `crates/brood-api/tests/api.rs`, `crates/brood-api/web/app.js` (the label of the new phase),
  `docs/HANDBOOK.md` (*Settings*), `docs/ARCHITECTURE.md` (step 1 of `brood up <folder>`).
- SEC-logins-given-from-host §7, §12 (keys apart), SEC-logins-given-from-host §18;
  API-settings-file-with-program-keys §2, §4, §6, §7, §8, and its *Enforcement*.
- Glossary: *Login*, *Workspace*.
- Golden path: `settings_are_listed_set_and_taken_back` in `crates/brood-cli/tests/settings.rs`;
  `the_settings_are_read_changed_and_hold_for_the_next_start` and
  `the_logins_a_start_gives_without_a_choice_are_told_for_a_folder_and_a_url` in
  `crates/brood-api/tests/api.rs`.
- Seam: unit tests of `settings.rs` and `workspace.rs` with a repository the test writes; the CLI's
  and the API's tests.

## Blocked by

- docs/plan/home-gh-git/05-logins-without-profiles.md

## Mode

with the human: the default decides which local folders get `gh`'s login, a mount of credentials
(OPS-agents-work-tickets-in-parallel §6). Stop: when the criteria pass, or after three failed
attempts at one.
