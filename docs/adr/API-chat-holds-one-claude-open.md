# API-chat-holds-one-claude-open: The chat of the web UI holds one Claude Code open for its conversation, and switches Remote Control on in it

- **Status:** 🟡 proposed
- **Date:** 2026-12-19
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-client/`, `crates/brood-api/`, the Claude Code endpoint, the conversations, and the terminal endpoint of the API where it starts Claude Code, the Claude chat and the button *Remote* of the web UI
- **Supersedes:** [API-claude-prompt-read-as-stream](API-claude-prompt-read-as-stream.md), [API-conversations-read-from-transcripts](API-conversations-read-from-transcripts.md)

## Context

The chat of the web UI (G-10) starts one headless Claude Code per prompt (G-8) and closes its input.
*Remote* starts a second one in a terminal that no page shows. The superseded ADRs keep the two from
writing at once, so the chat takes no prompt while *Remote* runs.

On 2026-12-19 the maintainer asked that the chat and the remote side share one content, in step.
They also reported that claude.ai did not show the connection at all. The page calls *Remote* on
once the hidden process ran for 3 seconds. A question or an error on its screen stays unseen.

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
  - with `--permission-prompt-tool stdio`, the process asked on standard output whether it may
    write a file, waited, and went on after the answer.
- **The control requests are not documented** in the pages on Remote Control and on headless runs,
  as read that day.
- **A Session already outlives its client**
  ([API-sessions-resume-where-stopped §2](API-sessions-resume-where-stopped.md)). It takes input
  from one client at a time, and `GET .../process` carries that input.
- **The history is on disk.** Claude Code writes each conversation to
  `projects/<project>/<id>.jsonl` in its configuration folder. The format is internal, and a line
  can have more than 100 KiB. Each message there has the `uuid` that it has on standard output.
- **What runs can be told.** `claude agents --json` prints each live conversation of its own
  container, and none of another container or of the host.
- **A transcript holds more than the chat.** It holds file contents. With the host's logins, the
  folder holds the transcripts of every project of the host.

## Decision

We will let the chat hold one Claude Code open as a Session for its conversation, and switch Remote
Control on in that process.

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
5. **One process per chat.** The web UI must start that process with the first prompt or with
   *Remote*, and send each further prompt to it. It must end it when the user opens another
   conversation or clears the chat. Where *Remote* is on, it must ask first.
6. **Found again.** A page opened again must attach to the process of its chat, where that still
   runs. What the Session no longer keeps, it must take from the transcript. It must show a message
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
10. **List.** `GET /api/v1/workspaces/{name}/conversations` must answer the conversations of the
    Workspace's folder, the latest first. Each has its id, the time of its last change, its size,
    and its state: `running`, `ended`, or `unknown`. It must name no conversation of another folder.
11. **State.** The API must take the state from `claude agents --json`, never from the files in
    Claude Code's folder `sessions`. Where that command is missing or fails, the state is `unknown`,
    and the answer says why. Where a Session of Brood runs the conversation, the list must name that
    Session. For that, the Brood Server must give each Session its id in the variable
    `BROOD_SESSION`. A Session that Claude Code does not name yet counts as `running` where its
    command resumes the conversation without `--fork-session`.
12. **Transcript.** `GET /api/v1/workspaces/{name}/conversations/{id}` must answer one part of the
    transcript, in whole lines, of at most 1 MiB or one line. Without a position it is the last
    part. `before` and `after` name a position in bytes, and the answer names where its part starts
    and ends.
13. **Within the Workspace.** The API must read as the Workspace's user, in its container, under the
    configuration folder that Claude Code has there. An id that is no UUID must be refused before
    anything is read.
14. **Kept nowhere else.** The API must not parse a line of a transcript, write to one, keep it, log
    it, or export it as telemetry. The browser must not store it.
15. **Shown.** The web UI must show the user's and the assistant's text, and name each tool used. It
    must skip a line it does not know. Where it can read no line, it must say so and offer the
    terminal. It must treat each text as text or Markdown, never as HTML.
16. **Run by another process.** A conversation may be `running` in a process that is no chat's, such
    as one in a terminal.
    - The web UI must then follow its transcript, and only while the page is visible.
    - It must send no prompt there. Where Brood has the Session, it must offer its terminal.
    - It must offer to go on in a copy, with `--fork-session`.
    - For `unknown` it must offer the copy too.
17. **One writer.** The web UI must open a process only on a conversation that is `ended`, or on a
    copy. An `ended` conversation may run in another container that shares the login. So the web UI
    must say this before the first prompt in a conversation opened from the list, and offer the copy
    there too. It leaves this out where the Workspace has no login.
18. **Remote Control in a terminal.** The terminal endpoint must take `remoteControl`, `resume`, and
    `fork` as before, for other clients. It must add `--fork-session` unless `fork=false` is given.
    The web UI must not use it for *Remote*.

**Out of scope:**

- a prompt from the chat into a Claude Code that the user started in a terminal;
- the text of an answer letter by letter;
- the same remote session after *Remote* was switched off and on again;
- an end of an open process that nobody uses, after a time;
- conversations of other folders, of subagents, and of worktrees;
- renaming, exporting, searching, or deleting a conversation;
- a working directory whose converted name has more than 200 characters, which Claude Code shortens;
- the same views in the CLI, where `claude --resume` offers them.

## Latitude

None.

## Alternatives considered

- **Only show the hidden terminal's error** — a small fix, after which claude.ai shows the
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
- **One process per prompt, as today** — nothing stays open between prompts. No process is there to
  be shared, or to wait for the answer to a permission.

## Sources / Prior art

- Claude Code, *Remote Control*: one conversation in step across devices, its requirements, and its
  errors — <https://code.claude.com/docs/en/remote-control>, read on 2026-12-19.
- Claude Code, *Headless* and *CLI reference*: `stream-json`, `--prompt-suggestions`, and no word of
  Remote Control with `-p` — <https://code.claude.com/docs/en/headless>,
  <https://code.claude.com/docs/en/cli-reference>, read on 2026-12-19, the latter in part.
- Claude Code, *Manage sessions* and *Agent view*: where transcripts lie, two writers on one, and
  `claude agents --json` — <https://code.claude.com/docs/en/sessions>,
  <https://code.claude.com/docs/en/agent-view>, read on 2026-12-19.
- The VS Code extension of Claude Code 2.1.353: its method `enableRemoteControl` and the request it
  sends.
- Runs of Claude Code 2.1.353 on 2026-12-19, as the context names them. The process held open stood
  in `claude agents --json` as a running conversation. Its messages had the same `uuid` in the
  transcript.

## Consequences

- Positive: the chat and claude.ai show one conversation, and both write into it.
- Positive: the user sees whether *Remote* is connected, with its link, or why it is not.
- Positive: the chat can ask for a permission, as Claude Code in the console does.
- Positive: a next prompt waits for no new process, and a page opened again goes on with a run.
- Negative / trade-offs: the web UI relies on control requests that Anthropic does not document. A
  new version of Claude Code can break *Remote* and the questions until Brood follows.
- Negative / trade-offs: an open process takes memory until the user ends it, also after the page
  closed. It stands in the list of Sessions.
- Negative / trade-offs: a Claude Code in the console stays a process of its own. The chat only
  reads along there.
- Negative / trade-offs: where logs are exported, they hold the lines of the open process, as they
  hold those of a prompt today. The link of the remote session is then among them. It opens only for
  the user's own account.
- Negative / trade-offs: the web UI reads an internal format of transcripts. A new version can leave
  a history empty until Brood follows.
- Negative / trade-offs: a user who resumes the conversation in a shell while the chat holds it open
  still makes two writers.
- Negative / trade-offs: two containers with one login and the same working directory share their
  conversations. Brood sees only the writer in its own.
- Negative / trade-offs: with a Claude Code that lacks `claude agents --json`, a chat opened again
  without its process goes on in a copy, after the user agreed.
- Negative / trade-offs: Claude Code gives `/a/b-c` and `/a/b/c` one folder of transcripts. In such
  a case the list names the conversations of both.
- Negative / trade-offs: Claude Code removes transcripts after 30 days by default, and the list
  loses them with it.
- Negative / trade-offs: how the process says that the remote side answered a question is not
  measured yet. The implementation measures it first, and clause 8 changes where it says nothing.
- Follow-ups: an end of open processes that nobody uses; a way to see a writer in another container.

## Enforcement

Tests in `crates/brood-api/tests/api.rs` will cite this ADR with a `Verifies:` marker. They run a
stand-in for `claude` and transcripts of their own. They check these:

- an open Claude Code is answered with its Session, and answers two lines sent one after the other;
- it runs on after its client left, and answers the next client;
- `open` with a `prompt` is refused, and a prompt with and without `detach` answers as before;
- a detached run that prints more than 4 MiB still delivers its last line, and its lines and exit
  reach the collector;
- the list names the conversations of the Workspace's folder, with their state and their Session,
  and none of another folder;
- the state is `unknown` where `claude agents --json` fails;
- the parts of a long transcript, read by `before` and by `after`, join to the whole file;
- an id such as `../x` is refused, and no line of a transcript reaches the collector;
- the terminal endpoint adds `--fork-session` with `resume` and `remoteControl`, and not with
  `fork=false`.

**Not mechanically decidable:** clauses 5 to 9 and 15 to 17. No test of this repository runs the
page's script, and a real Remote Control needs a login. The review of a change to the chat checks
them.
