# Ticket: an older Claude Code in a Workspace is told or brought up, and a new chat asks its own

## What to build

From the backlog entry of 2026-12-25, observed by the maintainer. The chat's model menu offered
"Opus", "Fable", "Sonnet", "Haiku", and "Default (Opus)", without versions and without *More
models*, where the Claude Code of Brood's Dev Container names "Opus 5.5" and the like, with *More
models*. Since 0.10.1 the page builds the menu from the answer of the Workspace's Claude Code to
`initialize`, so the names came from an older Claude Code. Two things follow:

- A start installs Claude Code only where the Workspace lacks it
  (OPS-programs-installed-from-host-copies). One the Workspace has already is never brought up to
  the host's version, and nothing tells the user that it is older. The human decides, at the start
  of this ticket, what a start does with an older one: bring it up to the host's copy, say so, or
  both, and whether that needs a successor of OPS-programs-installed-from-host-copies.
- The chat keeps the last answer, and a new chat takes it over, until the next process of Claude
  Code answers. A new chat offers no models of another Workspace's or an older answer: it shows
  the fixed list until its own Claude Code answers.

## Acceptance criteria

- [ ] Given a Workspace whose Claude Code is older than the host's copy, when a start runs, then it
      does what the human decided, and a test shows it through the fake engine.
- [ ] Given a chat that has kept an answer to `initialize`, when the user opens a new chat in
      another Workspace, then its menu offers the fixed list until that Workspace's Claude Code
      answers, by a page test.

## Read first

- Touches: `crates/brood-api/src/after_start.rs` (`provide_claude`, `has_claude`),
  `crates/brood-api/web/claude.js`, `crates/brood-api/web/app.js`,
  `crates/brood-api/tests/page/mod.rs`
- OPS-programs-installed-from-host-copies, API-chat-on-one-open-claude; the reading of
  `initialize` as ticket 16 leaves it in `claude.js`

## Blocked by

- docs/plan/one-place-per-concept/16-the-models-of-initialize-are-read-in-claude-js.md

## Mode

with the human: what a start does with an older Claude Code is the human's to decide, and may need
a successor ADR.
