# Ticket: a refused start names its kind in a field, and the page reads it there alone

## What to build

A start or a rebuild that the API refuses answers with `StartError`
(`crates/brood-api/src/lib.rs`). A refusal for host access carries `hostAccess`, one for a command
on the host carries `hostCommand`, but a refusal for the logins carries only its message. The page
(`crates/brood-api/web/app.js`, `begin()`) finds that one by the words `names the logins it gets`,
and tells Claude Code's from `gh`'s by a regular expression over the message
(`/\bgh login|localEnv:(GH|GITHUB)_/`). A test in `crates/brood-api/tests/api.rs` keeps the words
matched by reading the source of `app.js`.

The design revision of 2026-12-22 found this path reworked more than any other since 2026-12-08:

- `begin()` took seven fixes in two days: b8d10a3, b21930f, d208894, 7060190, 9a6a6e6, 21dce9a,
  e2bbd0d. They rework ea366b4, d120c1b, f0b5c09, and 272b28c.
- Review findings: "a refused start led to the wrong section" (hand-off f10ecb3, fixed by 21dce9a);
  "the page resumed and forgot the wrong things around a rebuild" (c860c85, round 1); "the command
  on the host was not tied to the one shown" (397b1c8, round 2).

The API names each kind of refusal as data: a refusal for the logins names the programs whose
login the Definition asks for, as `hostAccess` names paths and variables. The page decides where
it leads by the fields alone, for a start and a rebuild alike, and no test reads the page's source.

## Acceptance criteria

- [ ] Given a local folder whose Definition mounts `gh`'s login while the start gives none, when
      the API refuses the start, then its answer names `gh` in a field of its own, and a test of
      the API decides it without matching the message.
- [ ] Given the same refusal for Claude Code's login, and for both, when the API refuses the start,
      then the field names exactly those programs.
- [ ] Given a refused start and a refused rebuild of each kind (logins, host access, a command on
      the host), when the page receives the answer, then a page test sees it lead to the section
      that gives what was refused, as it does today.
- [ ] Given the change, when the suite runs, then no test reads `web/app.js` as text to keep a
      message matched, and the API's message may change its words without a test failing.

## Read first

- Touches: `crates/brood-api/src/lib.rs` (`StartError`, `run_start_steps`),
  `crates/brood-core/src/claude.rs` (where the refusal of a mount is made),
  `crates/brood-api/web/app.js` (`begin()`, `loginsRefused`),
  `crates/brood-api/tests/api.rs`, `crates/brood-api/tests/page/mod.rs`, `docs/API.md`
- [SEC-logins-sourced-per-program §12](../../adr/SEC-logins-sourced-per-program.md),
  [SEC-host-access-asked-each-start §5](../../adr/SEC-host-access-asked-each-start.md),
  [SEC-lifecycle-and-host-commands §4](../../adr/SEC-lifecycle-and-host-commands.md)
- `docs/CONVENTIONS.md`: "A start option or refusal has a test per source"

## Blocked by

- None (can start immediately)

## Mode

with the human: the answer of the API changes, and `docs/API.md` with it.
