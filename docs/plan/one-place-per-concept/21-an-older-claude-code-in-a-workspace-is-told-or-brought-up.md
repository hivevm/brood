# Ticket: an older Claude Code in a Workspace is told or brought up, and a new chat's menu is decided

## What to build

From the backlog entry of 2026-12-25, observed by the maintainer. The model menu of a chat offered
"Opus", "Fable", "Sonnet", "Haiku", and "Default (Opus)", without versions and without *More
models*. The web UI of Claude offered "Opus 5.6", "Sonnet 5.6", and more under *More models*. Since
0.10.1 the page builds the menu from the answer of the Workspace's Claude Code to `initialize`, so
the names came from that Claude Code. Its version was not checked, nor which Workspace it was; the
Claude Code 2.1.352 of Brood's Dev Container answers "Opus 5.5" and the like, with *More models*.
Two things follow:

- A start installs Claude Code only where the Workspace lacks it
  (OPS-programs-installed-from-host-copies). One the Workspace has already is never brought up to
  the host's version, and nothing tells the user that it is older.
- The chat keeps the last answer, and a new chat of the same Workspace takes it over (`newChat`
  copies the models of the chat before it), until the next process of Claude Code answers.

The human decides, at the start of this ticket:

- what a start does with an older Claude Code: bring it up to the host's copy, say so, or both, and
  whether that needs a successor of OPS-programs-installed-from-host-copies;
- what a new chat's menu offers until its own process answers: the fixed list, the kept answer
  marked as such, or nothing.

## Acceptance criteria

- [ ] Given a Workspace whose Claude Code is older than the host's copy, when a start runs, then it
      does what the human decided, and a test shows it through the fake engine.
- [ ] Given a chat that has kept an answer to `initialize`, when the user begins a new chat, then
      its menu offers what the human decided until the new process of Claude Code answers, by a
      page test.

## Read first

- Touches: `crates/brood-api/src/after_start.rs` (`provide_claude`, `has_claude`),
  `crates/brood-api/web/claude.js`, `crates/brood-api/web/app.js` (`keptModels`, the chat's
  `models`, `newChat`), `crates/brood-api/tests/page/mod.rs`
- OPS-programs-installed-from-host-copies, API-chat-on-one-open-claude; the reading of
  `initialize` as ticket 16 leaves it in `claude.js`

## Blocked by

- docs/plan/one-place-per-concept/04-propose-the-steps-before-a-start-and-of-a-removal-in-core.md
- docs/plan/one-place-per-concept/16-the-models-of-initialize-are-read-in-claude-js.md

## Mode

with the human: both questions above are the human's, and the first may need a successor ADR.
Ticket 04 goes first, since its ADR decides where the steps after a start, `provide_claude`
among them, stand.
