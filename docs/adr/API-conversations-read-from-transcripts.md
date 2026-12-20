# API-conversations-read-from-transcripts: The API lists a Workspace's conversations with Claude Code and passes their transcripts on, and one process at a time writes each

- **Status:** ⚪ superseded by API-chat-holds-one-claude-open
- **Date:** 2026-12-19
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, `crates/brood-client/`, the Claude chat and the button *Remote* of the web UI, the terminal endpoint of the API where it starts Claude Code

## Context

Claude Code runs in a Workspace in several ways (G-8): from the chat of the web UI, in a shell, with
Remote Control, or from an editor. The chat of the web UI (G-10) knows only what it sent itself. The
browser keeps the last 100 messages of it. Another browser starts empty.

*Remote* goes on in a copy of the chat's conversation. Neither side sees what the other says
afterwards. On 2026-12-19 the maintainer asked to bind the chat to a Claude Code that runs already,
remote or local, and to see its history.

Forces:

- **The history is on disk.** Claude Code writes each conversation as it goes to
  `projects/<project>/<id>.jsonl` in its configuration folder. `<project>` is the working
  directory with each character that is no letter or digit replaced by `-`.
- **The format is internal.** The documentation says that the entries change between versions. The
  supported readers are functions of the Agent SDK, which needs Node.js or Python.
- **Two writers lose messages.** The documentation warns of two processes on one transcript. The
  chat waits for its last process for that reason
  ([API-claude-prompt-read-as-stream §6](API-claude-prompt-read-as-stream.md)).
- **What runs can be told.** `claude agents --json` prints each live conversation with its id, its
  process, and whether it is busy, waiting, or idle. It is the documented way for scripts.
- **But only in its own container.** The command names no process of another container or of the
  host, also where both share one configuration folder.
- **No way in from outside.** A prompt reaches a live conversation only through its terminal, its
  Remote Control, or, for a background session, `claude --resume` at a terminal. A headless run with
  `--output-format`, as the chat starts it, is refused there.
- **A transcript holds more than the chat.** It holds each tool's result, and file contents with
  them. With the host's logins, the folder holds the transcripts of every project of the host.
- **They are large.** One line can have more than 100 KiB, and a long conversation many thousand
  lines.

## Decision

We will let the API list a Workspace's conversations and pass their transcripts on, and let one
process at a time write each.

1. **List.** `GET /api/v1/workspaces/{name}/conversations` must answer the conversations of the
   Workspace's folder, the latest first. Each has its id, the time of its last change, its size, and
   its state: `running`, `ended`, or `unknown`. It must name no conversation of another folder.
2. **State.** The API must take the state from `claude agents --json`, never from the files in
   Claude Code's folder `sessions`. Where that command is missing or fails, the state is `unknown`,
   and the answer says why. Where a Session of Brood runs the conversation, the list must name that
   Session. For that, the Brood Server must give each Session its id in the variable
   `BROOD_SESSION`. A Session that Claude Code does not name yet counts as `running` where its
   command resumes the conversation without `--fork-session`.
3. **Read.** `GET /api/v1/workspaces/{name}/conversations/{id}` must answer one part of the
   transcript, in whole lines, of at most 1 MiB or one line. Without a position it is the last part.
   `before` and `after` name a position in bytes, and the answer names where its part starts and
   ends.
4. **Within the Workspace.** The API must read as the Workspace's user, in its container, under the
   configuration folder that Claude Code has there. An id that is no UUID must be refused before
   anything is read.
5. **Passed on.** The API must not parse a line, write to a transcript, keep it, log it, or export
   it as telemetry. The browser must not store it.
6. **Shown.** The web UI must show the user's and the assistant's text, and name each tool used. It
   must skip a line it does not know. Where it can read no line, it must say so and offer the
   terminal. It must treat each text as it treats an answer of the chat, never as HTML.
7. **Followed.** While a conversation shown is `running`, the web UI must ask for what came `after`
   its last position, and only while the page is visible.
8. **One writer.** The web UI must send a prompt only to a conversation that is `ended`. For the
   others it must disable the prompt and offer these:
   - for `running`, the terminal of its Session, where Brood has one;
   - for `running` and `unknown`, to go on in a copy, with `--fork-session`.

   An `ended` conversation may run in another container that shares the login. So the web UI must
   say this before the first prompt in a conversation it opened from the list, and offer the copy
   there too. It leaves this out where the Workspace has no login.
9. **Remote without a copy.** *Remote* must start Claude Code on the chat's own conversation. The
   chat follows it meanwhile, and takes prompts again once Remote Control ended. The terminal
   endpoint takes `fork=false` for that. Without it, the endpoint must add `--fork-session` as
   before.

**Out of scope:**

- a prompt, an answer to a question, or a permission sent from the chat into a running
  conversation;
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
- **The chat types into the running terminal** — the user writes from both sides. Brood would guess
  from the screen whether Claude Code waits for a prompt, a permission, or a choice.
- **Each chat as a background session of Claude Code** — `claude --bg` and `claude attach` let
  several clients share one. The chat then loses `stream-json`, and with it the progress and the
  suggestions.
- **The chat stored by Brood on the host** — another browser sees it too. It still lacks what was
  said in a shell or by Remote Control.
- **Remote in a copy, as today** — no rule for who writes. The two histories part at the click.

## Sources / Prior art

- Claude Code, *Manage sessions*: where transcripts lie, that their format is internal, two writers
  on one, and a prompt to a background session — <https://code.claude.com/docs/en/sessions>, read on
  2026-12-19.
- Claude Code, *Agent view*: `claude agents --json` and its fields —
  <https://code.claude.com/docs/en/agent-view>, read on 2026-12-19.
- Claude Code, *Agent SDK, Sessions*: `listSessions()` and `getSessionMessages()` —
  <https://code.claude.com/docs/en/agent-sdk/sessions>, read on 2026-12-19.
- Claude Code, *Remote Control*: one conversation kept in sync across devices —
  <https://code.claude.com/docs/en/remote-control>, read on 2026-12-19.
- Claude Code 2.1.353 on 2026-12-19, with one configuration folder bound into several containers:
  the folder `sessions` held the files of conversations in four other containers that same day.
  `claude agents --json` named the two processes of its own container alone, a headless one among
  them.
- Claude Code 2.1.353 on 2026-12-19: `claude agents --json --cwd` named a running conversation of an
  editor, and three transcripts had lines of up to 150 KB in 20 to 22 kinds.

## Consequences

- Positive: the chat shows what was said in a shell, in an editor of the same container, and by
  Remote Control.
- Positive: another browser, and a page opened again, find the whole history.
- Positive: *Remote* and the chat share one conversation, one after the other.
- Negative / trade-offs: the web UI reads an internal format. A new version of Claude Code can leave
  a history empty until Brood follows.
- Negative / trade-offs: the chat only reads a running conversation. Its user goes to the terminal
  or to Remote Control to write.
- Negative / trade-offs: while *Remote* runs, the chat takes no prompt. The copy it had before is
  one more click.
- Negative / trade-offs: a user who resumes a conversation in a shell just after the chat checked
  its state still makes two writers.
- Negative / trade-offs: two containers with one login and the same working directory share their
  conversations. Brood sees only the writer in its own. The web UI says so, and cannot prevent it.
- Negative / trade-offs: with a Claude Code that lacks `claude agents --json`, every chat goes on in
  copies from its second prompt on, after the user agreed once. Each copy is a transcript of its
  own.
- Negative / trade-offs: each next prompt of a chat first asks for the state, which takes a moment.
- Negative / trade-offs: Claude Code gives `/a/b-c` and `/a/b/c` one folder of transcripts. In such
  a case the list names the conversations of both.
- Negative / trade-offs: a branch that Claude Code left, as after a rewind, shows in the history
  beside the one that went on.
- Negative / trade-offs: Claude Code removes transcripts after 30 days by default, and the list
  loses them with it.
- Follow-ups: a way to see a writer in another container; a prompt into a running conversation.

## Enforcement

Tests in `crates/brood-api/tests/api.rs` will cite this ADR with a `Verifies:` marker. They run a
stand-in for `claude` and transcripts of their own. They check these:

- the list names the conversations of the Workspace's folder, and none of another folder;
- the state follows `claude agents --json`, and is `unknown` where the command fails;
- the parts of a long transcript, read by `before` and by `after`, join to the whole file;
- an id such as `../x` is refused, and nothing is read;
- a line of an unknown kind comes through unchanged, and no line reaches the collector;
- a Session of Brood that runs a conversation is named;
- the terminal endpoint adds `--fork-session` with `resume` and `remoteControl`, and not with
  `fork=false`.

**Not mechanically decidable:** clauses 6 to 8. No test of this repository runs the page's script.
The review of a change to the chat checks them.
