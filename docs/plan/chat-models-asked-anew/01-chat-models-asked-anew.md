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
stream-json mode succeeds and names the models again, and one sent during a turn is answered at
once while the turn goes on to its result. Whether that answer holds models offered only after
the process started was not seen. The session must find out, by the documentation of Claude Code
or the Agent SDK or by a probe. Where a running process keeps the models of its start, or where
neither the documentation nor a probe tells, the session stops before any code and asks the human
whether asking again is still wanted, or whether the menu is to offer a fresh start of Claude Code
instead. The session must also find out whether a repeated `initialize` leaves the model, the
effort, and the mode chosen since as they were. Where it does not, the page sends them again after
the answer, as `applyOption` does. Where that cannot be told, the session stops and asks the
human.

## Acceptance criteria

- [ ] Given a chat whose kept models are those of an earlier answer, and a running Claude Code
      that now names others, when the page attaches to it, as after a reload, then the menu lists
      the models it names now, unmarked, and the browser keeps those.
- [ ] Given a running Claude Code that refuses the repeated `initialize`, names no models, or does
      not answer within `ANSWER_LIMIT`, when the page attaches to it, then the menu keeps the
      models it listed, marked or not as they were, and the chat takes prompts as before.
- [ ] Given a running Claude Code whose turn waits on a permission question, when the page
      attaches to it after a reload, then the menu lists the models it names now, the question
      shows, and once allowed the turn's answer shows.
- [ ] Given a chat whose model, effort, and mode were chosen after its Claude Code started, when
      the page attaches to it after a reload and asks, then the menus show them as chosen. This
      is a pin: a repeated `initialize` keeps them (see *Where it stands*).
- [ ] Given a new chat, when its own Claude Code has not answered yet, then the menu shows the
      models of the chat before, marked, as it does now.
- [ ] Given a chat that holds a Claude Code, when the user opens the model menu, then it shows an
      entry *Restart Claude Code* below *Effort*; given a chat that holds none, it shows no such
      entry.
- [ ] Given a chat whose Claude Code works on a turn, waits on a permission question, or runs
      Remote Control, when the user opens the model menu, then the restart entry is disabled.
- [ ] Given a chat whose Claude Code is idle, when the user chooses the restart entry, then the
      page ends the held Claude Code and starts another, as a prompt does after a refused option:
      it resumes the chat's conversation with the chat's model, effort, and mode.
- [ ] Given a restarted Claude Code that names other models than the one before, when it answered,
      then the menu lists the models it names, unmarked, and the browser keeps those.
- [ ] Given a restart whose new Claude Code does not start, when it fails, then the chat shows the
      error as a prompt's failed start shows it, and the next prompt starts Claude Code again.

## Read first

- Touches: `crates/brood-api/web/app.js` (`openClaude`, `attachTo`, `regain`, `saveChat`,
  `chatOf`, `showOptions`), `crates/brood-api/web/claude.js` (`initialize`, `modelsIn`).
- ADR: [API-chat-holds-one-open-claude](../../adr/API-chat-holds-one-open-claude.md), goal G-34
  of the specification.
- Golden path: the call of `claude.initialize()` after `startHeld` in `openClaude`, which drops
  the mark of kept models and saves the answer. The new ask goes where `attachTo` runs without
  `given`: the `isHeld` return of `openClaude` and both calls of `regain`. A start keeps its own
  ask, since `attachTo` runs after `startHeld` too.
- Seam of the tests: the page tests of the model menu in `crates/brood-api/tests/page/mod.rs`,
  `the_menus_offer_the_fixed_list_until_claude_code_names_models_and_keep_what_it_named` and
  `a_new_chat_marks_the_models_of_the_last_chat_until_its_own_claude_code_names_them`, whose
  stand-in Claude Code answers `initialize` with its `models.json`, which a test can change. A
  test that needs a refusal adds a switch to the stand-in as `refuses-model` does.

## Blocked by

- None (can start immediately)

## Mode

with the human: whether a running Claude Code names models offered after its start is not known,
and where it does not, the human decides what the menu offers in its place; and where a repeated
`initialize` resets the chosen options and the session cannot tell, the human decides too.

## Where it stands (2027-01-01, first session)

The session stopped before any code, at the first stop of the *Mode*.

- **A repeated `initialize` keeps the chosen options.** Probed on Claude Code 2.1.352 in this
  repository's Dev Container, `claude -p --input-format stream-json --output-format stream-json
  --verbose`, with `set_model`, `apply_flag_settings` (`effortLevel`), and `set_permission_mode`
  (`acceptEdits`) sent before a second `initialize`:
  - its answer holds `current_permission_mode: "acceptEdits"`;
  - `get_settings` after it answers `applied.effort: "max"` where `max` was applied;
  - the next turn's `system/init` names the model set (`claude-haiku-4-5-20251001`) and
    `permissionMode: "acceptEdits"`, and its `modelUsage` names that model.
  So the page need not send the options again after the new ask.
- **Whether a running Claude Code names models offered after its start is not settled.**
  - The documentation does not say. `code.claude.com/docs/en/agent-sdk/typescript` says only
    that `reinitialize()` sends `initialize` again and returns "a fresh result instead of the
    cached first-connect result", not whether the models in it are fetched anew.
    `code.claude.com/docs/en/model-config` says of an access change that "the `/model` picker
    reflects it the next time a session starts" (read through a summary, not verbatim).
  - No probe can show it here. This container's cached model catalog
    (`~/.claude/cache/model-catalog/*.json`, fetched at each start, `staleAt` about an hour
    later) names `claude-opus-5-6` and maps the alias `opus` to it, yet a fresh `initialize`
    here names `opus` as "Opus 5.5". Strings in the 2.1.352 binary say sessions with a claude.ai
    login take their models from a per-user model-selector service, not from that catalog. So
    the list in the answer comes from a service this session cannot change, and nothing new
    appears here to watch for.
  - The human's evidence does not tell either: the old process was never asked again.
- The human decides: ask again anyway (the ask at least fixes a list kept across reloads, and the
  answer is fresh where Claude Code fetches it anew), or offer a fresh start of Claude Code from
  the menu, or first test a second `initialize` on a process in their Workspace that has run
  since before a model was offered.

**The human's decision (2027-01-01):** both. The chat asks a running Claude Code again with
`initialize` when it attaches to one, and the model menu offers a restart of Claude Code, so that
models offered since its start show. The restart follows the path a prompt takes after a refused
option (`claude.renew` in the submit handler: `endHeld`, `forget`, `openClaude`). The `controls`
part of the fourth criterion was dropped, since the probe showed that a repeated `initialize`
keeps the chosen options.
