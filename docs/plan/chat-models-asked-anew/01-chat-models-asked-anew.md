# Ticket: the chat asks the Claude Code it attaches to for its models again

## What to build

The chat's model menu lists the models that Claude Code named when the chat last started one. A
chat that attaches to a Claude Code already running asks nothing, so the menu keeps an old list
for as long as that process runs, and the browser keeps it across reloads. Which models Claude
Code names depends on the account or the server, not on its version: on 2027-01-01, Claude Code
2.1.352 named Opus 5.6 and Sonnet 5.6 in the human's Workspace and neither in this repository's
Dev Container. The human's chat listed neither. This ticket comes from the backlog entry that
recorded it, which its commit deletes.

After this ticket, the chat asks the Claude Code for its models each time it attaches to one that
runs, as it does after a start, and the menu lists what it names now.

Observed on Claude Code 2.1.352 on 2027-01-01: a second `initialize` to the same process in
stream-json mode succeeds and names the models again. Whether that answer holds models offered
only after the process started was not seen. The session must find out, by the documentation of
Claude Code or the Agent SDK or by a probe. Where a running process keeps the models of its
start, asking again does not show new ones. The session then stops and asks the human whether the
menu is to offer a fresh start of Claude Code instead.

## Acceptance criteria

- [ ] Given a chat whose kept models are those of an earlier answer, and a running Claude Code
      that now names others, when the page attaches to it, as after a reload, then the menu lists
      the models it names now, and the browser keeps those.
- [ ] Given a running Claude Code that refuses the repeated `initialize`, or names no models,
      when the page attaches to it, then the menu keeps the models it listed, and the chat works
      as before.
- [ ] Given a running Claude Code in the middle of a turn, when the page attaches to it and asks,
      then the turn goes on and its answer is shown whole.
- [ ] Given a new chat, when its own Claude Code has not answered yet, then the menu shows the
      models of the chat before, marked, as it does now.

## Read first

- Touches: `crates/brood-api/web/app.js` (`openClaude`, `attachTo`, `regain`, `saveChat`,
  `chatOf`, `showOptions`), `crates/brood-api/web/claude.js` (`initialize`, `modelsIn`).
- ADR: [API-chat-holds-one-open-claude](../../adr/API-chat-holds-one-open-claude.md), goal G-34
  of the specification.
- Golden path: the call of `claude.initialize()` after `startHeld` in `openClaude`, which drops
  the mark of kept models and saves the answer.
- Seam of the tests: the page tests of the model menu in `crates/brood-api/tests/page/mod.rs`,
  `the_menus_offer_the_fixed_list_until_claude_code_names_models_and_keep_what_it_named` and
  `a_new_chat_marks_the_models_of_the_last_chat_until_its_own_claude_code_names_them`, whose
  stand-in Claude Code answers `initialize` with its `models.json`, which a test can change.

## Blocked by

- None (can start immediately)

## Mode

with the human: whether a running Claude Code names models offered after its start is not known,
and where it does not, the human decides what the menu offers in its place.
