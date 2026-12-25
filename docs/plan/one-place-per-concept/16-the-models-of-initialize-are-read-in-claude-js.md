# Ticket: the chat reads the models of Claude Code's `initialize` in `claude.js`

## What to build

`crates/brood-api/web/claude.js` holds the forms of Claude Code's control requests. The reading of
its answer to `initialize` stands in `app.js` instead: `keptModels`, `modelOf`, `modelsOf`,
`offeredIn`, `chosenOf`, `moreModels`, and the drop of an effort in `applyOption` (about lines
1344 to 1540 of a file of over 5000 lines). The answer's form is Claude Code's, undocumented, and
changes with its version.

`claude.js` reads the answer into the models and effort levels the menus offer, and `app.js`
builds the menus from that alone. The behaviour stays as it is.

Evidence: three fixes in a row in these functions after 146ed171 brought them: ff87589c,
4c9a171d (#127), and 000e47df (patch 0.10.2).

## Acceptance criteria

- [ ] Given the page tests of the model and effort menus, when the change lands, then they pass
      unchanged.
- [ ] Given `app.js`, when the change lands, then it reads no field of the answer to `initialize`.

## Read first

- Touches: `crates/brood-api/web/claude.js`, `crates/brood-api/web/app.js`,
  `crates/brood-api/tests/page/mod.rs`
- API-chat-on-one-open-claude; ticket 21 of this plan, on an older Claude Code, comes after this
  one and changes these functions

## Blocked by

- None (can start immediately)

## Mode

with the human: the page tests that decide it run only where a browser is found, which only CI
has, so a session sees them decide only after a push, and each push needs the human's instruction
(NUC-main-only-via-pr §2).
On 2026-12-25 the maintainer decided that this ticket goes before ticket 21, which fixes the model
list a new chat takes over in the functions this one moves.
