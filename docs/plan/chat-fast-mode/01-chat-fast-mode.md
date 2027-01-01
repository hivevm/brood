# Ticket: the chat's menu switches fast mode on and off, where Claude Code offers it

## What to build

Claude Code's own model menu carries a switch *Enable fast mode* under the effort; the chat of
the web UI has none. A user who chats through Brood cannot run a model in fast mode, though the
Claude Code of the Workspace knows it.

After this ticket, the chat's model menu shows the switch where the Claude Code of the Workspace
offers fast mode for the chosen model, and hides it where it does not. A switch turned on runs the
open Claude Code in fast mode from the next prompt on, as a change of the effort does now; turned
off, it runs without. A fresh Claude Code of the chat starts with the state the chat kept, and
the footer of the chat names fast mode beside the model and the effort while it is on.

Observed on Claude Code 2.1.352 on 2027-01-01, by `initialize` in stream-json mode:

- each model carries `supportsFastMode: true` where it takes fast mode, the key absent elsewhere;
- the answer holds `fast_mode_state` (`"off"`) and `fast_mode_disabled_reason`
  (`"sdk_opt_in_required"`);
- `/fast [on|off]` is a built-in command, "Toggle fast mode".

So fast mode in stream-json mode needs an opt-in, which nobody in this project has looked up. The
session must find in Claude Code's or the Agent SDK's documentation how a client opts in and how
it switches fast mode in an open Claude Code (a control request, a flag setting, or an argument at
start), and must probe that against the installed Claude Code before it builds on it. Where the
only way is the command `/fast` sent as a prompt, the session stops and asks the human, since that
puts a line into the conversation.

## Acceptance criteria

- [ ] Given a Claude Code whose `initialize` marks the chosen model with `supportsFastMode`, when
      the user opens the chat's model menu, then it shows a switch *Fast mode* in the state of
      the chat.
- [ ] Given a chosen model without `supportsFastMode`, or a Claude Code that names no models,
      when the user opens the menu, then it shows no switch.
- [ ] Given an open Claude Code, when the user turns the switch on, then the chat sends the opt-in
      and the switch to that Claude Code by the way the session found, and the next prompt runs
      in fast mode; turned off, it runs without.
- [ ] Given a chat whose fast mode is on, when a fresh Claude Code starts for it, as after a
      reload or a model that takes no fast mode and back, then it starts in fast mode, and the
      switch shows the state Claude Code reports.
- [ ] Given a Claude Code that refuses the switch, or reports `fast_mode_disabled_reason` after
      the opt-in, when the user turns it on, then the switch goes back to off and the chat says
      why, as a refused model does now.
- [ ] Given a chat whose fast mode is on, when the user looks at the chat's footer, then it names
      fast mode beside the model and the effort.

## Read first

- Touches: `crates/brood-api/web/app.js` (the menus of the model and the effort, `argsOf`, the
  control requests of the options), `crates/brood-api/web/claude.js` (`initialize`, `modelsIn`),
  and `crates/brood-api/src/lib.rs` where a start argument is needed.
- ADR: [API-chat-holds-one-open-claude](../../adr/API-chat-holds-one-open-claude.md), goal G-34
  of the specification.
- Golden path: the effort, which a menu changes in the open Claude Code by
  `apply_flag_settings` and which a fresh one gets as `--effort`.
- Seam of the tests: the page tests of the model menu in
  `crates/brood-api/tests/page/mod.rs`, such as
  `a_model_without_the_effort_resets_it_in_the_open_claude_code`, with a stand-in Claude Code
  whose `models.json` marks a model with `supportsFastMode`.

## Blocked by

- None (can start immediately)

## Mode

with the human: the opt-in is not yet known, and the way it works may put something into the
conversation or cost more per token, which the human decides.
