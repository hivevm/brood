# Ticket: each program's login is the host's or none, and the profiles, their commands, and their endpoints are gone

## What to build

The choice of logins keeps the grammar of SEC-logins-given-from-host §2: `host`, `none`,
`host:claude`, `host:gh`, and the two joined by a comma. Every other word, a profile's name
among them, is refused with a message that Brood keeps no profiles and names `host` and `none`.
The module of profiles goes, with `brood logins add`, `rm`, and `ls`, the API's endpoints that
make, list, or remove a profile, and the profiles in the settings dialog. `brood logins` keeps
`trust` and `untrust`.

Older records are read without widening a login:

- a container whose label `brood.logins` names a profile is refused for a start, and for a
  rebuild without a choice; a rebuild whose call names a choice makes it anew;
- a trusted entry that names a profile withholds that program's login and names the entry;
- the folder `brood/logins` stays as it is.

The key `logins.default` and its reading stay as they are until ticket 07; a profile in it now
reads as withheld for that program, as a trusted entry's does.

## Acceptance criteria

- [ ] Given `--logins work`, the API's `logins: "host:claude,work:gh"`, or `brood logins trust
      <source> work`, when Brood reads it, then it is refused, and the refusal says that Brood
      keeps no profiles and names `host` and `none` (SEC-logins-given-from-host §2, §14).
- [ ] Given `host:claude,host:gh`, when Brood writes the label, then it writes `host`
      (SEC-logins-given-from-host §2).
- [ ] Given a container whose label names a profile, when it is started by any source or rebuilt
      without a choice, then it is refused, naming the label, its text, the Workspace, that Brood
      keeps no profiles, `brood rm <name>`, and `brood rebuild <name> --logins <choice>`
      (SEC-logins-given-from-host §5).
- [ ] Given that container, when `brood rebuild <name> --logins host:claude` runs, then the new
      container has the label `host:claude` and only Claude Code's login
      (SEC-logins-given-from-host §5).
- [ ] Given a label that is no choice and names no profile, when it is started or rebuilt, then it
      is refused as before (SEC-logins-given-from-host §5).
- [ ] Given a trusted entry that names a profile, when its Git URL starts, then that program's login
      is withheld and the phase `logins-withheld` names the entry (SEC-logins-given-from-host §14).
- [ ] Given a folder `brood/logins` with profiles of an older Brood, when Workspaces start, then it
      is unchanged, and no command or endpoint lists or removes it
      (SEC-logins-given-from-host §6, §11).
- [ ] Given the CLI's help and the API, when they are listed, then no command and no endpoint makes,
      lists, or removes a profile; the handbook's table of commands agrees
      (SEC-logins-given-from-host §11).
- [ ] Given the tests that SEC-logins-given-from-host's *Enforcement* lists as going with the
      profiles, when this lands, then they are gone, and the ones it lists as kept still pass.
- [ ] Given the page, when the settings open, then no profile is offered, and a start refused for
      a login still leads to the section that gives it (SEC-logins-given-from-host §12).

## Read first

- Touches: `crates/brood-core/src/profiles.rs` (goes; its reading of the label moves),
  `crates/brood-core/src/claude.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/trust.rs`,
  `crates/brood-core/src/settings.rs`, `crates/brood-core/src/lib.rs`,
  `crates/brood-api/src/logins.rs`, `crates/brood-api/src/lib.rs`, `crates/brood-cli/src/main.rs`,
  `crates/brood-api/web/settings.js`, `crates/brood-api/web/index.html`,
  `crates/brood-api/tests/api.rs`, `crates/brood-api/tests/page/mod.rs`,
  `crates/brood-cli/tests/settings.rs`, `crates/brood-cli/tests/claude.rs`, `docs/HANDBOOK.md`
  (*Login profiles* goes), `docs/ARCHITECTURE.md` (the module `profiles`, the endpoints of
  `logins`), `docs/API.md`.
- SEC-logins-given-from-host §2, §5, §6, §11, §14, and its *Enforcement*, which lists the tests
  that stay, change, and go.
- Glossary: *Login*, *Trusted source*, *Workspace*.
- Golden path: `the_logins_carry_over_and_an_option_wins` and
  `a_label_of_the_logins_brood_cannot_read_is_refused_by_name` in `rebuild.rs`.
- Seam: unit tests of `brood-core` over the fake Backend; `crates/brood-api/tests/api.rs`; the CLI's
  `crates/brood-cli/tests/settings.rs`; the page tests.

## Blocked by

- docs/plan/home-gh-git/02-accept-the-five-adrs.md

## Mode

with the human: it changes which login a Workspace gets, the mounts of credentials that
OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer. Stop: when the criteria pass, or
after three failed attempts at one, or where a test the ADR lists as kept has to change what it
checks; the session then hands off.
