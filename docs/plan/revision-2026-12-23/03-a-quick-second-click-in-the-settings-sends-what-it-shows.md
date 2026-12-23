# Ticket: a quick second click in the settings sends what the user sees

## What to build

The settings dialog of the web UI writes a host setting by `changeHost` in
`crates/brood-api/web/settings.js`. Each change queues a `PATCH` and then a re-read of all
settings on one chain, `askHost`, and each re-read sets every control anew by `apply()`. A re-read
that a change before queued can land after the user's next click and show a switch as it was. A
click in that window then turns the switch from the state shown back, and sends the opposite of
what the user meant.

The hand-off of #111 (c9319dec, *Flaky*) found it: the page test
`a_choice_is_a_menu_or_segments_of_the_page_and_sets_what_its_select_holds` failed twice under
`scripts/check-all.sh`, since a re-read showed Claude Code's switch as it was and the test's click
turned it the wrong way. The test now sets each switch and fires `change`, so it no longer meets
the race. The hand-off names it "a small, real bug of the web UI", likely shared by the other
host controls `apply()` sets, and asks for a backlog entry, which nobody wrote.

A re-read must not undo a value the user changed after the request it answers was sent. A page
test that clicks twice in that window decides it.

## Acceptance criteria

- [ ] Given a host switch and a re-read of the settings held back by the test's server, when the
      user clicks the switch twice before that re-read answers, then the setting the API holds at
      the end is the one the switch shows, decided by a page test that clicks.
- [ ] Given the same for a choice of segments, such as `logins.gh`, when the user picks two values
      in turn, then the API holds the second.
- [ ] Given a failed `PATCH`, when the re-read answers, then the control shows the value the API
      holds, as today.

## Read first

- Touches: `crates/brood-api/web/settings.js` (`askHost`, `changeHost`, `apply`, `applyHost`),
  `crates/brood-api/tests/page/mod.rs`
- `docs/adr/API-settings-file-with-program-keys.md`
- `docs/CONVENTIONS.md`: "A choice in the web UI has the page's own look"

## Blocked by

- None (can start immediately)

## Mode

with the human: the page tests need Chromium, which the Dev Container lacks, so only CI decides
them, and a click's timing is judged by hand in a browser too.
