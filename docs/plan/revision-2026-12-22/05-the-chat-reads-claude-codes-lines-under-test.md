# Ticket: tests compute how the chat reads Claude Code's lines, in both of their dialects

## What to build

The chat of the page reads Claude Code's lines in two dialects: the transcript of a conversation
(`isMeta`) and the live output of a running Claude Code (`isSynthetic`). One reader, `said()` of
`crates/brood-api/web/conversations.js`, exported as `spoken`, decides what the chat shows of each
line; `claude.js`, `tools.js`, and about 1,800 lines of `app.js` show it.

The design revision of 2026-12-22 found this reading reworked and unreviewed by tests:

- 0c7258b ("the chat does not show what Claude Code tells itself as the user's message") reworks
  a4bfc37, on the maintainer's report.
- Hand-offs 0a5fdab and 4432cfb: "no test computes any of this, since none runs the page's
  scripts"; the review found three faults there that the pinning test passed.
- 9a6a6e6 and 9ae6f1b rework the chat's scrolling twice; hand-off 2264906 took three rounds.

The page tests of `crates/brood-api/tests/page/mod.rs` run the page's scripts in Chromium since
7265f71. A table of recorded lines of both dialects feeds `spoken` on a page, and a test decides
for each line what the chat shows. No Node.js runs
([API-ui-through-local-http-api](../../adr/API-ui-through-local-http-api.md)).

It waits for the ticket of page tests that find an empty page, since the harness these tests run
on must say first why a page stays empty.

## Acceptance criteria

- [ ] Given a table of lines of both dialects, each with what the chat must show, when a page test
      feeds them to the chat, then it decides each row, and a new row needs no new test code.
- [ ] Given a line Claude Code writes to itself as the user (`isMeta` in a transcript, `isSynthetic`
      live), when the chat reads it, then it shows no message of the user. The row fails against
      a4bfc37's reading.
- [ ] Given a tool call and its result, a thought, and an agent's report in each dialect, when the
      chat reads them, then it shows each as one block, as G-35 says.

## Read first

- Touches: `crates/brood-api/web/conversations.js` (`said()`, `spoken`),
  `crates/brood-api/web/claude.js`, `crates/brood-api/web/app.js` (the chat),
  `crates/brood-api/web/tools.js`,
  `crates/brood-api/tests/page/mod.rs`
- `docs/adr/API-chat-on-one-open-claude.md`,
  [API-conversations-listed-by-transcript §5](../../adr/API-conversations-listed-by-transcript.md),
  `docs/adr/API-ui-through-local-http-api.md`
- `docs/SPECIFICATION.md` G-35, G-36

## Blocked by

- docs/plan/page-tests-find-empty-page/01-page-tests-find-empty-page.md

## Mode

with the human: Claude Code's lines are no supported interface, and which recorded lines the table
holds is the human's to judge.
