# Ticket: the start form offers a switch for `gh`'s login, preset and explained, and the settings offer each program's login in its own section

## What to build

The web UI catches up with ticket 07.

- The section of Claude Code offers `logins.claude`, and the section of GitHub offers
  `logins.gh`. Each change leaves the other key as it is. The section of GitHub holds no setting of
  git.
- For a local folder, the start form offers one switch for `gh`'s login, preset by the settings
  and the GitHub remote, and says why: the remote it found, or that it found none.
- For a Git URL that a trusted entry matches, it offers the same switch, preset by the entry. For
  one that no entry matches, it offers no switch and names no login.
- Where the user turns the switch, the start names the whole choice; where not, it names none.
- A new trusted entry presets `gh` for an entry of `github.com` alone.

## Acceptance criteria

- [ ] Given the settings, when the section of Claude Code changes `logins.claude`, then `logins.gh`
      is as it was, and the other way round (SEC-logins-given-from-host §12).
- [ ] Given a local folder with a GitHub remote, when the start form opens, then the switch of `gh`
      is on and names the remote; without one, it is off and says none was found
      (SEC-logins-given-from-host §12, §18).
- [ ] Given that form, when the user turns the switch and starts, then the request names the whole
      choice, such as `host:claude`; when the user does not, the request names no choice
      (SEC-logins-given-from-host §12).
- [ ] Given a Git URL that a trusted entry matches, when the form opens, then it offers the switch
      preset by the entry, and names the entry; for an untrusted Git URL, it offers no switch and
      names no login (SEC-logins-given-from-host §12).
- [ ] Given a start again of an existing Workspace, when the UI starts it, then it names the old
      container's choice; a rebuild names none (SEC-logins-given-from-host §12).
- [ ] Given a start refused for a withheld login, when the page shows it, then it leads to the
      trusted sources for a Git URL, else to the program's section, and offers no start with the
      host's logins (SEC-logins-given-from-host §12).
- [ ] Given the dialog to add a trusted entry, when its host is `github.com`, then the preset gives
      `gh`; otherwise it withholds it (SEC-logins-given-from-host §12).
- [ ] The page tests that set `logins.default` and the helper `rebuilt` use the new keys
      (*Enforcement*); the handbook's *The sidebar and the starts* and *The settings dialog* agree.

## Read first

- Touches: `crates/brood-api/web/app.js`, `crates/brood-api/web/settings.js`,
  `crates/brood-api/web/index.html`, `crates/brood-api/src/start_preview.rs` (the remote and the
  preset for a form), `crates/brood-api/src/lib.rs`, `crates/brood-api/tests/page/mod.rs`,
  `crates/brood-api/tests/api.rs`, `docs/HANDBOOK.md` (*The web UI and the local API*),
  `docs/ARCHITECTURE.md` (`web/`, `start_preview`).
- SEC-logins-given-from-host §12, §14, §18; API-settings-file-with-program-keys §11.
- Glossary: *Trusted source*, *Login*.
- Conventions: *A choice in the web UI has the page's own look* (a switch is `role="switch"`).
- Golden path: `the_start_dialog_asks_what_to_install_and_tells_the_logins_it_does_not_ask_for`,
  `a_start_refused_for_a_login_leads_to_the_section_that_gives_it`, and
  `a_choice_is_a_menu_or_segments_of_the_page_and_sets_what_its_select_holds` in the page tests.
- Seam: the page tests, and one API test for what the preview answers.

## Blocked by

- docs/plan/home-gh-git/07-login-keys-and-gh-by-remote.md

## Mode

with the human: the switch decides whether a Workspace, a trusted Git URL's among them, gets `gh`'s
login, a mount of credentials (OPS-agents-work-tickets-in-parallel §6). Stop: when the criteria
pass, or after three failed attempts at one page test; a page test that fails without a cause is a
defect, not a retry.
