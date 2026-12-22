# Ticket: the web UI offers git in a section of its own and the choice of git at a start

## What to build

The settings dialog gains a section of git, apart from GitHub's: a form for each git profile, with
name, address, and signing key, saved to `git.profiles`, and the choice of `git.default`. The start
form offers the choice of git for a local folder and a Git URL alike. It names no choice where the
user changes none, so that `git.default` decides, and a start again names the old container's
choice.

## Acceptance criteria

- [ ] Given the settings, when the section of git opens, then it offers each git profile's name,
      address, and signing key, and the choice of `git.default`; the section of GitHub holds no
      setting of git (SEC-git-config-given-read-only §4, §14).
- [ ] Given that form, when the user adds or changes a git profile and saves, then `git.profiles`
      holds it, and every key of another section is as it was (SEC-git-config-given-read-only §14;
      API-settings-file-with-program-keys §11).
- [ ] Given a git profile in use, when the user removes it, then the page shows the API's refusal
      with what names it (SEC-git-config-given-read-only §12).
- [ ] Given the start form of a local folder or a Git URL, when it opens, then it offers `host`,
      `none`, and each git profile; when the user changes nothing, the request names no `git`; when
      the user chooses, it names the choice (SEC-git-config-given-read-only §14).
- [ ] Given a start again of an existing Workspace in the web UI, when it starts, then it names the
      old container's choice of git (SEC-git-config-given-read-only §14).
- [ ] The page tests carry `Verifies: SEC-git-config-given-read-only`; the handbook's *The settings
      dialog* names the section.

## Read first

- Touches: `crates/brood-api/web/settings.js`, `crates/brood-api/web/app.js`,
  `crates/brood-api/web/index.html`, `crates/brood-api/web/style.css`,
  `crates/brood-api/tests/page/mod.rs`, `docs/HANDBOOK.md` (*The settings dialog*, *The sidebar and
  the starts*).
- SEC-git-config-given-read-only §4, §12, §14; API-settings-file-with-program-keys §11.
- Glossary: *git profile*.
- Conventions: *A choice in the web UI has the page's own look*.
- Golden path: `the_folder_git_urls_are_cloned_into_is_chosen_among_the_hosts_folders` and
  `a_choice_is_a_menu_or_segments_of_the_page_and_sets_what_its_select_holds` in the page tests;
  the start form's switch of `gh` from ticket 08.
- Seam: the page tests of `brood-api`.

## Blocked by

- docs/plan/home-gh-git/10-git-profiles.md
- docs/plan/home-gh-git/08-gh-switch-in-start-form.md

## Mode

unattended:
- a test decides each criterion: the page tests;
- its scope is the web UI's scripts and their page tests; it adds no endpoint, and a wrong result
  costs one revert;
- it mounts nothing and changes no ADR or specification; the API it calls decides the mounts, and
  it runs under the cap of two open tickets of OPS-agents-work-tickets-in-parallel §5;
- a wrong result shows as a failed page test or in the review, and a revert of the branch undoes
  it; the page tests passing in CI prove it right;
- stop: after three failed attempts at one page test, or two hours, or where a criterion needs a
  change of the API; the session then writes its state here and hands off.
