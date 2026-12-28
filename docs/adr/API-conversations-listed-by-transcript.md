# API-conversations-listed-by-transcript: The API lists a Workspace's conversations with Claude Code with their state, and passes their transcripts on as they are

- **Status:** 🟢 accepted
- **Date:** 2026-12-19
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, `crates/brood-client/`, `crates/brood-server/`, the conversations of the API, and the Claude chat of the web UI

## Context

Claude Code runs in a Workspace from the chat of the web UI, from a terminal, by Remote Control, or
from an editor. Claude Code keeps a transcript of each conversation. G-35 asks that the UI list the
conversations of a Workspace's folder with their state, let the user go on with one that ended, and
offer a copy of any other.

Forces:

- **The history is on disk.** Claude Code writes each conversation to
  `projects/<project>/<id>.jsonl` in its configuration folder. The format is internal, and a line
  can have more than 100 KiB. Each message there has the `uuid` that it has on standard output.
- **What runs can be told.** `claude agents --json` prints each live conversation of its own
  container, and none of another container or of the host.
- **A transcript holds more than the chat.** It holds file contents. Each Workspace keeps
  `projects/` and `sessions/` apart: in a folder of its own where it has the host's login of
  Claude Code ([OPS-claude-data-kept-per-workspace §5](OPS-claude-data-kept-per-workspace.md)),
  and in a volume of its own where not
  ([OPS-claude-data-kept-per-workspace §8](OPS-claude-data-kept-per-workspace.md)). So it holds
  the transcripts of its own conversations alone.
- **Two writers lose messages.** Claude Code's documentation warns of two processes on one
  transcript. So a conversation that runs elsewhere takes no prompt from the chat
  ([API-chat-holds-one-open-claude §10](API-chat-holds-one-open-claude.md)).

## Decision

We will let the API list a Workspace's conversations and pass their transcripts on as they are. The
web UI reads along where another process writes.

1. **List.** `GET /api/v1/workspaces/{name}/conversations` must answer the conversations of the
   Workspace's folder, the latest first. Each has its id, the time of its last change, its size, and
   its state: `running`, `ended`, or `unknown`. It must name no conversation of another folder.
2. **State.** The API must take the state from `claude agents --json`, never from the files in
   Claude Code's folder `sessions`. Where that command is missing or fails, the state is `unknown`,
   and the answer says why. Where a Session of Brood runs the conversation, the list must name that
   Session. For that, the Brood Server must give each Session its id in the variable
   `BROOD_SESSION`. A Session that Claude Code does not name yet counts as `running` where its
   command resumes the conversation without `--fork-session`.
3. **Transcript.** `GET /api/v1/workspaces/{name}/conversations/{id}` must answer one part of the
   transcript, in whole lines, of at most 1 MiB or one line. Without a position it is the last part.
   `before` and `after` name a position in bytes, and the answer names where its part starts and
   ends.
4. **Within the Workspace.** The API must read as the Workspace's user, in its container, under the
   configuration folder that Claude Code has there. An id that is no UUID must be refused before
   anything is read.
5. **Kept nowhere else.** The API must not parse a line of a transcript, write to one, keep it, log
   it, or export it as telemetry. The browser must not store it.
6. **Shown.** The web UI must show the user's and the assistant's text, and name each tool used. It
   must skip a line it does not know. Where it can read no line, it must say so and offer the
   terminal. It must treat each text as text or Markdown, never as HTML.
7. **Run by another process.** A conversation may be `running` in a process that is no chat's, such
   as one in a terminal.
   - The web UI must then follow its transcript, and only while the page is visible.
   - It must send no prompt there. Where Brood has the Session, it must offer its terminal.
   - It must offer to go on in a copy, with `--fork-session`.
   - For `unknown` it must offer the copy too.

**Out of scope:**

- conversations of other folders, of subagents, and of worktrees;
- renaming, exporting, searching, or deleting a conversation;
- a working directory whose converted name has more than 200 characters, which Claude Code shortens;
- the same views in the CLI, where `claude --resume` offers them.

## Latitude

None.

## Alternatives considered

- **The Agent SDK in the Workspace** — it reads the transcripts by a supported interface. It needs
  Node.js or Python in each image, or a runtime that Brood installs there.
- **Parse the transcript in the API** — each client gets messages in Brood's own form. The API then
  follows each change of an internal format, and a new version of Claude Code breaks every client at
  once.
- **Only the terminal** — a running conversation opens as a Session today, with nothing to build. It
  shows one screen and no history to scroll, and nothing of a Claude Code that Brood did not start.
- **The chat stored by Brood on the host** — another browser sees it too. It still lacks what was
  said in a shell or by Remote Control.

## Sources / Prior art

- Claude Code, *Manage sessions* and *Agent view*: where transcripts lie, two writers on one, and
  `claude agents --json` — <https://code.claude.com/docs/en/sessions>,
  <https://code.claude.com/docs/en/agent-view>, read on 2026-12-19.
- Runs of Claude Code 2.1.353 on 2026-12-19. The process held open stood
  in `claude agents --json` as a running conversation. Its messages had the same `uuid` in the
  transcript.

## Consequences

- Positive: the user finds each conversation of the folder, whichever way it was started, and its
  history.
- Negative / trade-offs: the web UI reads an internal format of transcripts. A new version can leave
  a history empty until Brood follows.
- Negative / trade-offs: the conversations of a Workspace from before its own data folder stay in
  the host's folder, and leave the list once it is rebuilt
  ([OPS-claude-data-kept-per-workspace §12](OPS-claude-data-kept-per-workspace.md)).
- Negative / trade-offs: with a Claude Code that lacks `claude agents --json`, a chat opened again
  without its process goes on in a copy, after the user agreed.
- Negative / trade-offs: Claude Code gives `/a/b-c` and `/a/b/c` one folder of transcripts. In such
  a case the list names the conversations of both.
- Negative / trade-offs: Claude Code removes transcripts after 30 days by default, and the list
  loses them with it.
- Follow-ups: none.

## Enforcement

These tests cite this ADR with a `Verifies:` marker. They run a stand-in for `claude` and
transcripts of their own.

- `the_conversations_of_the_folder_are_listed_with_their_state` in `crates/brood-api/tests/api.rs`
  checks these:
  - the list names the conversations of the Workspace's folder, with their state and their
    Session, and none of another folder;
  - the state is `unknown` where `claude agents --json` fails.
- `a_transcript_is_read_in_whole_lines_and_passed_on_as_it_is` in the same file checks these:
  - the parts of a long transcript, read by `before` and by `after`, join to the whole file;
  - an id such as `../x` is refused, and no line of a transcript reaches the collector.
- The module of tests in `crates/brood-api/src/conversations.rs` checks these:
  - a folder is named as Claude Code names it;
  - only a UUID is an id;
  - a part holds whole lines alone.
- The page tests in `crates/brood-api/tests/page/mod.rs` run the page in a headless Chromium. They
  check parts of clauses 6 and 7:
  - `the_chat_reads_each_line_of_both_dialects_of_claude_code_as_its_table_says` (clause 6);
  - `an_ended_conversation_goes_on_and_a_running_one_goes_on_in_a_copy` (clause 7);
  - `the_menu_of_the_conversations_goes_to_each_prompt_of_the_chat`,
    `a_chat_whose_conversation_is_gone_begins_a_new_one_with_its_options`, and
    `a_chat_that_could_not_read_its_list_begins_anew_once_claude_code_finds_no_conversation`.

**Not mechanically decidable:** the parts of clauses 6 and 7 that no page test above covers. One
is that the page follows a transcript only while it is visible. The review of a change to the chat
checks them.
