# API-chat-holds-one-restartable-claude: The chat of the web UI holds one Claude Code open for its conversation, switches Remote Control on in it, and restarts it from the model menu

- **Status:** 🟡 proposed
- **Date:** 2027-01-01
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-client/`, `crates/brood-api/`, the Claude Code endpoint and the terminal endpoint of the API where it starts Claude Code, the Claude chat, its model menu, and the button *Remote* of the web UI
- **Supersedes:** [API-chat-holds-one-open-claude](API-chat-holds-one-open-claude.md)

## Context

The chat of the web UI keeps one Claude Code running for its conversation (G-34). It passes each
prompt to it, shows its answers and the tools it uses, and passes on each permission it asks for.
The same conversation goes on at a terminal or on another device, by Claude Code's Remote Control.
On 2026-12-19 the maintainer asked that the chat and the remote side share one content, in step.

Forces:

- **Two writers lose messages.** Claude Code's documentation warns of two processes on one
  transcript. Sharing a conversation therefore needs one process that both sides write to.
- **One process can serve both.** With `--input-format stream-json`, a headless Claude Code stays
  open and takes a prompt per line. The VS Code extension runs its chat so. It sends that process
  the control request `remote_control`, and no terminal is involved.
- **Measured without the extension**, with Claude Code 2.1.353 and the maintainer's login:
  - the request was answered with the link of the remote session, also after a first prompt;
  - once connected, it answered a prompt from its input, and then one typed on claude.ai, which
    arrived on standard output with its answer;
  - without a login, the answer was an error with its reason in words;
  - switched off and on again, the process got a new remote session with a new link;
  - with `--permission-prompt-tool stdio`, the process asked on standard output whether it may write
    a file, waited, and went on after the answer.
- **The control requests are not documented** in the pages on Remote Control and on headless runs,
  as read that day.
- **A Session already outlives its client**
  ([API-sessions-resume-where-stopped §2](API-sessions-resume-where-stopped.md)). It takes input
  from one client at a time, and `GET .../process` carries that input.
- **A running process may keep the models of its start.** The maintainer saw this on 2027-01-01
  in their own Workspace.
  - The chat listed no Opus 5.6 while its Claude Code had run there since 09:46.
  - A fresh `claude -p` in the same container, with the same `HOME` and `CLAUDE_CONFIG_DIR`, named
    Opus 5.6 to `initialize`.
  - After the maintainer ended the old process and sent a prompt, the menu showed Opus 5.6.
  - This repository's Dev Container names no 5.6 model, so that behaviour cannot be seen there.
  - In this repository's Dev Container, a second `initialize` to a running Claude Code 2.1.352
    answers with its models. It keeps the model, the effort, and the mode chosen since, as probes
    showed that day.
  - Whether that answer holds models offered after the process started was not seen. The
    documentation does not say.
  - So the maintainer asked for both: the page asks again where it attaches, and the model menu
    restarts Claude Code. API-chat-holds-one-open-claude let the web UI start the process only
    with the first prompt or with *Remote*, so the restart needs this record.
- **The history is on disk.** Claude Code writes each conversation into a transcript, which
  [API-conversations-listed-by-transcript](API-conversations-listed-by-transcript.md) passes on.
  Each message there has the `uuid` that it has on standard output.

## Decision

We will let the web UI hold one Claude Code open for a chat, and read and write it over the
existing process stream. Remote Control is switched on in that same process.

1. **Open.** `POST /api/v1/workspaces/{name}/claude` takes an optional `open`. With `"open": true`
   and no `prompt`, the API must start `claude -p` with the given `args` as a Session. It must leave
   its input open and answer `{ "session": <id> }` as soon as it runs.
2. **Unchanged.** With a `prompt`, the endpoint must answer as before, with and without `detach`. It
   must refuse `open` together with a `prompt`.
3. **Read and written.** The client reads and writes the Session with
   `GET /api/v1/workspaces/{name}/process?session=<id>`. The API must add no second stream for it.
4. **Claude Code's lines stay its own.** The API must pass input and output on as they are, and
   parse neither. Where logs are exported, the API must read a detached or open Session as a watcher
   from its start. This watcher must leave the exit to the client.
5. **One process per chat.** The web UI must start that process with the first prompt, with
   *Remote*, or with *Restart Claude Code* in the model menu. It must send each further prompt to
   it. It must end it when the user opens another conversation or clears the chat. Where *Remote*
   is on, it must ask first.
   - *Restart Claude Code* must end the process and start another on the same conversation, with
     the chat's model, effort, and mode.
   - It must be disabled while Claude Code works on a turn, waits on a question, or runs Remote
     Control.
6. **Found again.** A page opened again must attach to the process of its chat, where that still
   runs. It must ask that process for its models with `initialize`, and keep the models it names.
   What the Session no longer keeps, it must take from the transcript. It must show a message
   once, by its `uuid`. A page whose Session another page took over must say so and offer to take it
   back.
7. **Remote.** *Remote* must send the control request `remote_control` to the chat's own process.
   - It must count as on only once Claude Code answered with the link of the remote session. The web
     UI must then show that link.
   - Where Claude Code refuses or does not answer within 30 seconds, the web UI must show the reason
     and leave *Remote* off.
   - A connection that Claude Code reports as failed later must show too.
   - The web UI must show a prompt from the remote side, with its answer, as one of the chat. Both
     sides may send prompts at any time.
   - Only the user's click switches *Remote* on.
8. **Questions.** The web UI must show each permission Claude Code asks for, with the tool and its
   input, and send the user's answer. It must take the question away once it was answered on the
   remote side. Without an answer, Claude Code waits. The web UI must never answer by itself.
9. **Suggestions.** The web UI must ask for suggestions only where its setting allows it. Where
   Claude Code refuses the flag, the web UI must start it again without the flag.
10. **One writer.** The web UI must open a process only on a conversation that is `ended`, or on a
    copy. Each Workspace keeps its own transcripts, by
    [OPS-claude-data-kept-per-workspace §5](OPS-claude-data-kept-per-workspace.md) and
    [OPS-claude-data-kept-per-workspace §8](OPS-claude-data-kept-per-workspace.md), so no other
    container writes them.
    - An `ended` conversation may still run in a Claude Code of the same container that Brood did
      not start, such as one in a terminal.
    - So the web UI must say this, with the host's login or without, before the first prompt in a
      conversation opened from the list. It must offer the copy there too.
11. **Remote Control in a terminal.** The terminal endpoint must take `remoteControl`, `resume`, and
    `fork` as before, for other clients. It must add `--fork-session` unless `fork=false` is given.
    The web UI must not use it for *Remote*.

**Out of scope:**

- a prompt from the chat into a Claude Code that the user started in a terminal;
- the text of an answer letter by letter;
- the same remote session after *Remote* was switched off and on again;
- an end of an open process that nobody uses, after a time.

## Latitude

None.

## Alternatives considered

- **Only ask a running Claude Code again** — the page asks it with `initialize` where it attaches,
  and starts nothing. Where the process keeps the models of its start, a new model shows only once
  the user clears the chat or the process ends.
- **The menu only ends Claude Code, and the next prompt starts another** — a refused option renews
  the process so, and the old clause 5 would stand. The menu would show the old models until the
  user sends a prompt. The maintainer wanted to see the new models before prompting.
- **Restart on each attach** — the page ends a running Claude Code whenever it attaches, as after a
  reload. A reload would then end a turn that runs, or a question that waits, and Remote Control
  with them.
- **Restart by itself after a time** — the web UI would end a process older than some age. No age
  tells when a model was offered, and an end that nobody asked for loses the same as above.
- **Clear the chat to see new models** — possible without a change. The user loses the
  conversation in the chat, and nothing says that this is the way.

- **A warning of another container that shares the login** — an earlier text of clause 10 gave that
  reason, and left the warning out without a login. It did not stand: each Workspace keeps its own
  transcripts, so no other container writes them, while a Claude Code of the same container that
  Brood did not start still may.
- ***Remote* on the chat's own conversation, in a second process** — an earlier decision. *Remote*
  started Claude Code in a terminal on the conversation, the chat followed the transcript, and it
  took prompts again once Remote Control ended. It did not stand: the maintainer asked that both
  sides write into one content, in step. The terminal was on no page either, so its error stayed
  unseen.
- **Only show that hidden terminal's error** — a small fix, after which claude.ai shows the
  connection. The chat still takes no prompt while *Remote* runs, and follows the transcript some
  seconds behind.
- **A second process on a copy, as *Remote* first did** — both sides write at any time. The two
  histories part at the click.
- **The chat types into the running terminal** — it reaches a Claude Code started in the console
  too. Brood would guess from the screen whether Claude Code waits for a prompt, a permission, or a
  choice.
- **`claude remote-control` as a server** — it is documented, and one process holds many remote
  sessions. No way is documented for a local program to write into one of them.
- **Each chat as a background session of Claude Code** — `claude --bg` and `claude attach` let
  several clients share one. The chat then loses `stream-json`, and with it the progress, the
  suggestions, and the questions.
- **The Agent SDK in the Workspace** — it wraps the same control requests, and reads transcripts by
  a supported interface. It needs Node.js or Python in each image, or a runtime that Brood installs.
- **The API speaks the control requests** — a client needs to know nothing of Claude Code. The API
  then follows each change of an undocumented format, and breaks every client at once.
- **A WebSocket of its own for the chat** — it repeats the messages of `.../process` in a second
  stream, with its own documentation and tests.
- **One process per prompt, read as a detached Session** — an earlier decision. Nothing stays open
  between prompts. It did not stand: no process is there to be shared with the remote side, or to
  wait for the answer to a permission.
- **The waiting endpoint with `stream-json` and a larger limit** — the smallest change. The user
  still sees nothing during the run, the answer waits for the suggestion, and a longer run passes
  any limit.
- **The waiting endpoint that keeps the last 4 MiB** — it saves `result` in a long run, and changes
  what other clients of the API get. It shows nothing during the run either.

## Sources / Prior art

- Claude Code, *Remote Control*: one conversation in step across devices, its requirements, and its
  errors — <https://code.claude.com/docs/en/remote-control>, read on 2026-12-19.
- Claude Code, *Headless* and *CLI reference*: `stream-json`, `--prompt-suggestions`, and no word of
  Remote Control with `-p` — <https://code.claude.com/docs/en/headless>,
  <https://code.claude.com/docs/en/cli-reference>, read on 2026-12-19, the latter in part.
- The VS Code extension of Claude Code 2.1.353: its method `enableRemoteControl` and the request it
  sends.
- Runs of Claude Code 2.1.353 on 2026-12-19, as the context names them. The process held open stood
  in `claude agents --json` as a running conversation. Its messages had the same `uuid` in the
  transcript.
- Probes of Claude Code 2.1.352 on 2027-01-01: a second `initialize` answered with the models, and
  `current_permission_mode`, the applied effort of `get_settings`, and the next turn's `system/init`
  kept the options chosen before it.
- Claude Agent SDK, *TypeScript reference*: `reinitialize()` sends `initialize` again, and says
  nothing of whether the models in its answer are fetched anew —
  <https://code.claude.com/docs/en/agent-sdk/typescript>, read on 2027-01-01.
- Claude Code, *Model configuration*: no word of a running session that learns of new models —
  <https://code.claude.com/docs/en/model-config>, read on 2027-01-01.
- Claude Code, *Manage sessions*: two writers on one transcript —
  <https://code.claude.com/docs/en/sessions>, read on 2026-12-19.

## Consequences

- Positive: the chat and claude.ai show one conversation, and both write into it.
- Positive: the user sees whether *Remote* is connected, with its link, or why it is not.
- Positive: the chat can ask for a permission, as Claude Code in the console does.
- Positive: a next prompt waits for no new process, and a page opened again goes on with a run.
- Positive: a model offered after the process started reaches the menu by one click, and the
  conversation goes on.
- Negative / trade-offs: the restart ends the process, so what it held in memory alone goes, such
  as a background task it ran. The transcript keeps the conversation.
- Negative / trade-offs: the web UI relies on control requests that Anthropic does not document. A
  new version of Claude Code can break *Remote* and the questions until Brood follows.
- Negative / trade-offs: an open process takes memory until the user ends it, also after the page
  closed. It stands in the list of Sessions.
- Negative / trade-offs: a Claude Code in the console stays a process of its own. The chat only
  reads along there.
- Negative / trade-offs: where logs are exported, they hold the lines of the open process, as they
  hold those of a prompt today. The link of the remote session is then among them. It opens only for
  the user's own account.
- Negative / trade-offs: a user who resumes the conversation in a shell while the chat holds it open
  still makes two writers.
- Negative / trade-offs: how the process says that the remote side answered a question is not
  measured yet. The implementation measures it first, and clause 8 changes where it says nothing.
- Follow-ups: an end of open processes that nobody uses.

## Enforcement

Tests in `crates/brood-api/tests/api.rs` cite this ADR with a `Verifies:` marker. They run a
stand-in for `claude` and check these:

- an open Claude Code is answered with its Session, and answers two lines sent one after the
  other, in `claude_held_open_answers_line_by_line_and_outlives_its_client`;
- it runs on after its client left, and answers the next client, in the same test;
- `open` with a `prompt` is refused, in the same test;
- a prompt with and without `detach` answers as before, in
  `claude_runs_headless_with_a_prompt_and_reports_its_status` and
  `a_detached_prompt_is_read_while_claude_code_runs`;
- a detached run that prints more than 4 MiB still delivers its last line, in
  `a_detached_prompt_keeps_its_last_line_past_every_limit`;
- its lines and exit reach the collector, in
  `serve_sends_its_spans_the_metrics_and_the_logs_of_its_workspaces_to_the_collector` and
  `a_headless_prompt_whose_client_left_is_sent_on`;
- the terminal endpoint adds `--fork-session` with `resume` and `remoteControl`, and not with
  `fork=false`, in `claude_in_the_terminal_takes_remote_control_a_conversation_and_a_model`;
- the web UI asks for a flag and starts again without it where Claude Code refuses it, in
  `the_web_ui_asks_for_thoughts_and_goes_on_without_where_claude_code_refuses_the_option`.

`an_observer_reads_the_exit_and_leaves_it_for_the_sessions_client` in
`crates/brood-client/tests/sessions.rs` checks that a watcher leaves the exit to the client
(clause 4).

The page tests in `crates/brood-api/tests/page/mod.rs` run the page in a headless Chromium against
the same stand-in. They cite this ADR and check parts of clauses 5 to 10:

- `the_chat_shows_the_answers_and_the_tools_and_passes_a_permission_on`, and the tests of the
  question card, such as
  `a_question_card_pages_between_its_questions_and_a_choice_moves_to_the_next` and
  `send_all_stays_disabled_until_every_question_has_an_answer_and_decline_denies` (clause 8);
- `a_chat_whose_conversation_is_gone_begins_a_new_one_with_its_options` and
  `a_chat_that_could_not_read_its_list_begins_anew_once_claude_code_finds_no_conversation`
  (clauses 6 and 10);
- `remote_control_of_a_chat_whose_conversation_is_gone_begins_a_new_one` (clause 7);
- `the_chat_reads_each_line_of_both_dialects_of_claude_code_as_its_table_says`;
- `the_model_menu_restarts_claude_code_so_that_it_names_its_models_anew` (clause 5, the restart).

**Not mechanically decidable:** a real Remote Control needs a login, which no test of CI may hold.
So no test decides these:

- that *Remote* connects and shows its link;
- that a prompt of the remote side shows in the chat;
- that a question answered there leaves the chat.

The review of a change to the chat checks them. It checks the parts of clauses 5 to 10 that no
page test above covers too.
