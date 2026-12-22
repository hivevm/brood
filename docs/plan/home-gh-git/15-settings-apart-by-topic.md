# Ticket: each key of the settings belongs to one topic, and the dialog shows each topic in a section of its own

## What to build

`brood-core` lists each key with its topic: Claude Code, GitHub, git, Git sources, or Telemetry,
as API-settings-file-with-program-keys §2 names it. The settings dialog shows a section per topic,
each offering only its topic's keys, `claude.dataFolder` in the section of Claude Code among them.
The section of GitHub says that it gives only `gh`'s login and installation. A change of one key
leaves each key of another topic as it was, and no value names another topic's things.

## Acceptance criteria

- [ ] Given the list of keys in `brood-core`, when it is read, then each key of clause 2 stands with
      its built-in value and its topic, and no `logins.default`
      (API-settings-file-with-program-keys §2, §11).
- [ ] Given each key of one topic, when it is changed by `brood-core`, then each key of every other
      topic is as it was (API-settings-file-with-program-keys §11).
- [ ] Given a value of a key of Claude Code, GitHub, or git, when it names a login, `gh`, a git
      profile, `claude.dataFolder`, or a folder of Claude Code's data that belongs to another of the
      three, then it is refused (API-settings-file-with-program-keys §11).
- [ ] Given the settings dialog, when it opens, then it has the sections Claude Code, GitHub, git,
      Git sources, and Telemetry, each with only its keys, and `claude.dataFolder` in the section
      of Claude Code (API-settings-file-with-program-keys §11; OPS-claude-data-kept-per-workspace).
- [ ] Given the section of GitHub, when it opens, then it says that it gives only `gh`'s login and
      installation (API-settings-file-with-program-keys §11).
- [ ] Each test carries `Verifies: API-settings-file-with-program-keys`; the handbook's *The
      settings dialog* agrees.

## Read first

- Touches: `crates/brood-core/src/settings.rs`, `crates/brood-api/web/settings.js`,
  `crates/brood-api/web/index.html`, `crates/brood-api/tests/page/mod.rs`, `docs/HANDBOOK.md`
  (*The settings dialog*).
- API-settings-file-with-program-keys §2, §11, and its *Not mechanically decidable* paragraph.
- Glossary: *git profile*, *Trusted source*.
- Golden path: `the_telemetry_section_tells_whether_each_signal_arrives` in the page tests; the
  tests of the list of keys in `settings.rs`.
- Seam: unit tests of `settings.rs` and the page tests.

## Blocked by

- docs/plan/home-gh-git/08-gh-switch-in-start-form.md
- docs/plan/home-gh-git/11-git-in-web-ui.md
- docs/plan/home-gh-git/12-claude-data-with-login.md

## Mode

unattended:
- a test decides each criterion: the unit tests of the settings and the page tests;
- its scope is the list of keys and the dialog; a wrong result costs one revert;
- it mounts nothing, changes no ADR or specification, and runs under the cap of two open tickets
  of OPS-agents-work-tickets-in-parallel §5;
- a wrong result shows as a failed test or in the review, and a revert of the branch undoes it; the
  tests passing in CI prove it right;
- stop: after three failed attempts at one test, or two hours, or where a key's topic seems wrong
  against the table of clause 2; the session then writes its state here and hands off.
