# Ticket: The model menu's leftovers, and the sidebar in a narrow window

## What to build

What the review of the model menu left untested or open, and the sidebar's width in a narrow
window:

- a refused change of the model puts back the effort the choice dropped;
- tests see the dropped effort reach the open Claude Code, and a reload and a new conversation
  take the kept list of models;
- the sidebar is 288 pixels wide in a window of 64rem or less too.

## Acceptance criteria

- [ ] Given an effort chosen and a model chosen whose levels lack it, when the user chooses that
      model, then the open Claude Code gets the default effort, as the stand-in records.
- [ ] Given that choice, when Claude Code refuses the change of the model, then the page shows the
      model and the effort as before the choice, and the open Claude Code keeps both.
- [ ] Given a chat that kept Claude Code's list of models, when the page reloads, or the user
      begins a new conversation, then the model menu offers that list before Claude Code answers
      again.
- [ ] Given a window of 64rem or less, when the page opens, then the sidebar is 288 pixels wide,
      and the details beside the Workspace keep their own narrow width.

## Read first

- Touches: `crates/brood-api/web/app.js`, `crates/brood-api/web/style.css`,
  `crates/brood-api/tests/page/mod.rs`
- Golden path: `setOption`, `applyOption`, and `newChat` in the page; the narrow `@media` block of
  the style sheet. The seam is the page tests: the chat's stand-in `speaking_with` and the tests
  `the_model_menu_offers_the_models_claude_code_names` and `the_sidebar_is_as_wide_as_claude_s`.
  A narrow window is set by the DevTools protocol's `Emulation.setDeviceMetricsOverride`, which
  the page tests call through `Page::call`.

## Blocked by

- None (can start immediately)

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
