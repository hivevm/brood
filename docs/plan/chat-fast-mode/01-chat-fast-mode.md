# Ticket: the chat's menu switches fast mode on and off, where Claude Code offers it

## What to build

The model menu of Claude Code in the Claude desktop app carries a switch *Enable fast mode*
under the effort; the chat of the web UI has none. A user who chats through Brood cannot run a
model in fast mode, though the Claude Code of the Workspace knows it.

After this ticket, the chat's model menu shows the switch where the Claude Code of the Workspace
offers fast mode for the chosen model, and hides it where it does not. A switch turned on runs the
open Claude Code in fast mode from the next prompt on, as a change of the effort does now; turned
off, it runs without. A fresh Claude Code of the chat starts with the state the chat kept, and
the model button under the prompt names fast mode beside the model and the effort while it is on.

Observed on Claude Code 2.1.352 on 2027-01-01, by `initialize` in stream-json mode:

- each model carries `supportsFastMode: true` where it takes fast mode, the key absent elsewhere;
- the answer holds `fast_mode_state` (`"off"`) and `fast_mode_disabled_reason`
  (`"sdk_opt_in_required"`);
- `/fast [on|off]` is a built-in command, "Toggle fast mode (Opus 5.5)".

So fast mode in stream-json mode needs an opt-in, which nobody in this project has looked up. The
command's description names one model, while `supportsFastMode` marks several, so the session must
also settle whether fast mode is a property of the chosen model or switches the model. The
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
- [ ] Given an open Claude Code, when the user turns the switch on, then the open Claude Code
      receives `apply_flag_settings` with `{"fastMode": true}`, which is the opt-in and the switch
      at once, and the chat asks `initialize` again and shows the `fast_mode_state` it answers;
      turned off, it receives `{"fastMode": false}` and the state it reports is off.
- [ ] Given a chat whose fast mode is on, when a fresh Claude Code starts for it, as after a
      reload, then it starts with `--settings {"fastMode":true}` beside `--model` and `--effort`,
      and the switch shows the state Claude Code reports.
- [ ] Given a chat whose fast mode is on, when the user picks a model without
      `supportsFastMode`, then the switch is hidden, the chat keeps fast mode on, and the open
      Claude Code runs without it; when the user picks a model that takes it again, then the
      chat sends `apply_flag_settings` with `{"fastMode": true}` after `set_model`, and fast mode
      is on again. (A Claude Code started with `--settings` on a model without fast mode stays
      off after `set_model` unless the chat sends it again; see *Where it stands*, probe G.)
- [ ] Given a Claude Code that answers the switch with an error, or that reports
      `fast_mode_state` `"off"` after it, with a `fast_mode_disabled_reason` or without one (as
      Fable 5.2 did here), when the user turns it on, then the switch goes back to off and the
      chat says why: the reason's meaning where one came, else that Claude Code keeps fast mode
      off for this model.
- [ ] Given a chat whose fast mode is on, when the user looks at the model button under the
      prompt, then it names fast mode beside the model and the effort.
- [ ] Given a model menu that shows the switch, when the user looks at it, then a short note
      beside it says that fast mode is billed at a higher rate; turning it on asks for no
      confirmation.
- [ ] Given an open Claude Code that reports `fast_mode_state` `"cooldown"`, when the user opens
      the model menu, then the switch shows on, with a note that fast mode is paused for now.

## Read first

- Touches: `crates/brood-api/web/app.js` (the menus of the model and the effort, `argsOf`, the
  control requests of the options), `crates/brood-api/web/claude.js` (`initialize`, `modelsIn`),
  and `crates/brood-api/src/lib.rs` where a start argument is needed.
- ADR:
  [API-chat-holds-one-restartable-claude](../../adr/API-chat-holds-one-restartable-claude.md),
  goal G-34 of the specification.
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
conversation or change what a prompt costs, which the human decides.

## Where it stands

Research session of 2027-01-01, on Claude Code 2.1.352. No code yet; the code waits until
`chat-models-asked-anew` lands on `main`, since it touches the same files.

### Answers

1. **Opt-in.** The opt-in is the flag setting `fastMode: true` itself, given at start as
   `--settings '{"fastMode":true}'` or in an open Claude Code by the control request
   `apply_flag_settings` with `{"fastMode": true}`. No settings file is written, and no separate
   opt-in exists.
2. **Switch in an open Claude Code.** `apply_flag_settings` with `{"fastMode": true}` or
   `{"fastMode": false}`, as the effort is switched now. `/fast` as a prompt is not needed, so
   nothing goes into the conversation. There is no `set_fast_mode` control request.
   `apply_flag_settings` merges: a later `{"effortLevel": ...}` leaves `fastMode` in force.
3. **Property of the model, not a switch of it.** The setting asks for fast mode; Claude Code
   serves it only on a model that takes it, and reports `off` on any other, without changing
   the model. Only the interactive `/fast` switches the model, to Opus 5.5. Going back to a
   model that takes it turns fast mode on again, except in one case (probe G). `supportsFastMode`
   alone does not promise it: Fable 5.2 carries it and stayed `off` without a reason on this
   account, and Opus 4.8 carries it though the docs say its fast mode was removed.
4. **Report.** `initialize`, asked again in an open Claude Code, answers the current
   `fast_mode_state` (`"on"`, `"off"`, `"cooldown"`) and, where something blocks it,
   `fast_mode_disabled_reason`. `system/init` and each `result` carry the same two keys.
   `initialize` does not name the current model.

### Sources

- https://code.claude.com/docs/en/agent-sdk/typescript, reason codes under `SDKResultMessage`:
  "`sdk_opt_in_required` | The session hasn't opted in to fast mode: pass `fastMode: true` in the
  `settings` option or through `applyFlagSettings()`". Under `applyFlagSettings()`: "Changes
  settings on a running session without restarting the query." and "**Applied by the next turn,
  and can apply sooner when you turn it off**: `fastMode`". `Options.settings`: "Populates the
  flag-settings layer in the precedence order. Change at runtime with `applyFlagSettings()`."
  `SDKControlInitializeResponse`: `fast_mode_state?: "off" | "cooldown" | "on";` and
  `fast_mode_disabled_reason?: FastModeDisabledReason;`. `fast_mode_disabled_reason`: "why fast
  mode isn't available right now. Absent when nothing blocks fast mode, though a request may
  still run at standard speed. During the cooldown after a fast mode rate limit, Claude Code
  reports `fast_mode_state: "cooldown"` with no reason code". The other codes: `free`,
  `preference`, `extra_usage_disabled`, `network_error`, `unknown`, `not_first_party`,
  `disabled_by_env`, `model_not_allowed`, `pending`.
- https://code.claude.com/docs/en/fast-mode: "To use `/fast` in non-interactive mode outside a
  cloud session, start the session with fast mode in its `--settings` value. If you then toggle
  fast mode, the change affects that session only." with the example `claude -p "..." --model
  claude-opus-5-5 --settings '{"fastMode": true}'`. "On the Anthropic API, fast mode is
  supported on Fable 5.2, Opus 5.5, and Opus 5. It isn't generally available for Opus 5.6".
  "When you enable fast mode with `/fast`: On the Anthropic API, Claude Code switches you from
  most models without fast mode to Opus 5.5 by default". "When you disable fast mode with
  `/fast` again, you remain on your current model." "Fast mode with Fable 5.2 or Opus 5.5 also
  depends on your organization's usage tier." Billing: "making the model up to 2.5x faster at a
  higher cost per token"; "The first time you enable fast mode in a conversation, the
  conversation so far is billed as a cache write at fast mode pricing."; "**Pro, Max, and
  Ultra**: you pay for fast mode from your usage credits."; "Fast mode usage draws directly from
  usage credits, even if you have remaining usage on your plan."
- https://code.claude.com/docs/en/settings-reference (index table): "`fastMode` | Turn fast
  mode on for sessions where it's available" and "`fastModePerSessionOptIn` | Require
  developers to turn fast mode on each session". The doc's entry for the latter says a
  `--settings` `fastMode: true` still counts unless managed settings set it (read as a summary,
  not verbatim).
- The binary of 2.1.352 holds the Remote Control refusal "cannot be changed over Remote Control
  (only effortLevel and ultracode, or fastMode alone, can)": `fastMode` alone passes Remote
  Control.

### Probes

Driven by a script outside the repo (`/tmp/fastprobe/probe.py`), each as `claude -p
--input-format stream-json --output-format stream-json --verbose <args>`, with control requests
only; each process ended by closing its input. `~/.claude/settings.json` had the same SHA-256
before and after.

- A, no args: `initialize` → `fast_mode_state: "off"`, `fast_mode_disabled_reason:
  "sdk_opt_in_required"`; `supportsFastMode: true` on `default`, `opus` (Opus 5.5), `fable`
  (Fable 5.2), `claude-opus-5`, `claude-opus-4-8`; absent on Sonnet, Haiku, Fable 5.1, Fable 5,
  Sonnet 5, Opus 4.7, Opus 4.6. `apply_flag_settings {"fastMode":true}` → `success`;
  `initialize` → `"on"`, no reason. `{"fastMode":false}` → `"off"`, `"sdk_opt_in_required"`.
  `{"fastMode":null}` → the same.
- B, `--settings {"fastMode":true}`: `initialize` → `"on"`. `{"fastMode":false}` → `"off"`,
  `"sdk_opt_in_required"`; `{"fastMode":true}` → `"on"`.
- D, `--model haiku`: `apply_flag_settings {"fastMode":true}` → `"off"`, no reason.
  `{"subtype":"set_fast_mode","enabled":true}` → `error`, "Unsupported control request subtype:
  set_fast_mode", `error_code: "unsupported_request"`.
- E, `--settings {"fastMode":true} --model claude-opus-5-5`: `"on"`; `set_model haiku` →
  `"off"`; `set_model claude-opus-5-5` → `"on"`.
- F, `--model haiku`, then `apply_flag_settings {"fastMode":true}` → `"off"`; `set_model
  claude-opus-5-5` → `"on"`.
- G (and C), `--settings {"fastMode":true} --model haiku`: `"off"`, no reason; `set_model
  claude-opus-5-5` → still `"off"`; `apply_flag_settings {"fastMode":true}` → `"on"`;
  `set_model claude-opus-5-6` → `"off"`; `set_model fable` → `"off"`.
- H, `--settings {"fastMode":true}`, default model: `"on"`; `set_model sonnet` → `"off"`;
  `set_model` without a model → answers `claude-opus-5-5`, `"on"`.
- I, `--settings {"fastMode":true} --model claude-opus-5-5`: `"on"`; `set_model fable` →
  `"off"`, no reason; back to `claude-opus-5-5` → `"on"`; `set_model claude-opus-5-6` →
  `"off"`; back → `"on"`.
- J, `--settings {"fastMode":true} --effort low`: `apply_flag_settings {"effortLevel":"high"}`
  and `{"effortLevel":null}` leave `"on"`. `{"fastMode":"yes"}` → `error`, "apply_flag_settings:
  nothing in this request was applied and earlier settings stay in force. Fix or remove these
  invalid settings and send it again: fastMode".
- One prompt on Haiku without fast mode (`--model haiku --no-session-persistence`, "Reply with
  the single word OK."): `system/init` and `result` each carry `fast_mode_state: "off"`,
  `fast_mode_disabled_reason: "sdk_opt_in_required"`.

Not probed: a prompt in fast mode (billing, the human's call), a switch while a turn runs, and
a switch under Remote Control. The docs say `fastMode` applies by the next turn rather than
being refused while busy, and the binary says Remote Control lets `fastMode` alone through; a
refusal still comes back as an error answer and falls under the criterion of refusals.

### Decided by the human, 2027-01-01

- Billing: the switch carries a short note that fast mode is billed at a higher rate. No
  confirmation dialog.
- `cooldown`: the switch shows on, with a note that fast mode is paused for now.
- Live test: no session sends a real prompt in fast mode. The tests use the stand-in Claude Code;
  the human tries the real switch after the merge.
