# API-claude-prompt-read-as-stream: The API starts Claude Code with a prompt as a detached Session on request, and a client reads it as it comes

- **Status:** ⚪ superseded by API-chat-holds-one-claude-open
- **Date:** 2026-12-19
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-client/`, `crates/brood-api/`, the Claude Code endpoint of the API, and the Claude chat of the web UI

## Context

The Claude chat of the web UI sends a prompt with `POST /api/v1/workspaces/{name}/claude` (G-8,
G-10). The API answers once Claude Code ended. The user sees nothing of a run that takes minutes.

Claude Code also suggests the next prompt, headless too, with `--prompt-suggestions`. The flag needs
`--output-format stream-json` and `--verbose`.

Forces:

- **The suggestion comes after the answer.** Measured with Claude Code 2.1.352 in three runs: the
  line `result` came first, and `prompt_suggestion` 1.1 seconds later in two of them. The process
  ended half a second after that. The first run gave no suggestion.
- **The stream is larger than the answer.** It repeats each tool's result. The API keeps the first
  4 MiB of each stream and drops the rest, while `result` is among the last lines.
- **Streams run over WebSocket**
  ([API-ui-through-local-http-api §2](API-ui-through-local-http-api.md)).
- **A prompt is a Session already.** The endpoint starts one, and `GET .../process` reads a process
  Session as it prints. The tab Run starts tasks detached and reads them that way.
- **Telemetry reads it from its start**
  ([OPS-serve-exports-telemetry-over-otlp §5](OPS-serve-exports-telemetry-over-otlp.md)).
- **The flag is new.** A Workspace may hold a Claude Code that does not know it. It then ends with
  `error: unknown option` and status 1, before it runs the prompt.

## Decision

We will start a prompt to Claude Code as a detached Session on request, and let the client read it
over the existing process stream.

1. **Start.** `POST /api/v1/workspaces/{name}/claude` takes an optional `detach`. With
   `"detach": true`, the API must answer `{ "session": <id> }` as soon as the Session runs. It must
   close the Session's input, as without `detach`.
2. **Read.** The client reads the Session with `GET /api/v1/workspaces/{name}/process?session=<id>`.
   The API must add no second stream for it.
3. **Unchanged.** Without `detach`, the endpoint must answer as before, with its limit of 4 MiB per
   stream.
4. **Telemetry.** Where logs are exported, the API must read a detached Session as a watcher from
   its start, and send its lines as it does without `detach`. This watcher must leave the exit to
   the client, since a Session goes once a client confirmed its exit.
5. **Claude Code's lines stay its own.** The API must pass the output on as it is. It must not parse
   it. The client asks for `stream-json` in `args` and reads the lines.
6. **The chat.** The web UI must show the answer when the line `result` comes, and not wait for the
   end of the process. Two processes must not write one conversation. So the web UI must start its
   next prompt only once the process of the last one ended.
7. **Suggestions.** The web UI must ask for suggestions only where its setting allows it. Where
   Claude Code refuses the flag, the web UI must send the same prompt again without it.

**Out of scope:**

- the text of an answer letter by letter, which `--include-partial-messages` would give;
- a page that goes on reading a run after a reload, which the Session's id makes possible;
- an answer of the user to a question or a permission that Claude Code asks for in a run.

## Latitude

None.

## Alternatives considered

- **A WebSocket of its own that takes the prompt and streams the run** — one round trip, and the API
  reads the output itself, so telemetry needs no watcher. It repeats the messages of `.../process`
  in a second stream, with its own documentation and tests.
- **An HTTP answer sent in pieces, or Server-Sent Events** — `fetch` reads it, and no second request
  is needed. [API-ui-through-local-http-api §2](API-ui-through-local-http-api.md) puts streams on
  WebSocket, so that ADR would have to be superseded.
- **The waiting endpoint with `stream-json` and a larger limit** — the smallest change. The user
  still sees nothing during the run, the answer waits for the suggestion, and a longer run passes
  any limit.
- **The waiting endpoint that keeps the last 4 MiB** — it saves `result` in a long run, and changes
  what other clients of the API get. It shows nothing during the run either.
- **The API parses the lines and sends messages of its own** — a client needs to know nothing of
  Claude Code. The API then follows each change of that format.

## Sources / Prior art

- Claude Code, *CLI reference*, on `--prompt-suggestions` and what it requires —
  <https://code.claude.com/docs/en/cli-reference>.
- Claude Code, *Interactive mode*, on when a suggestion is skipped, on its keys, and on its use of
  the plan's limits — <https://code.claude.com/docs/en/interactive-mode>.
- Claude Code, *Headless*, on `stream-json` as one JSON object per line —
  <https://code.claude.com/docs/en/headless>.
- Three runs of Claude Code 2.1.352 on 2026-12-19, for the order of the lines and the field
  `suggestion`, which the documentation does not name.
- The code of `brood-api`: `start_detached` in `run.rs` starts tasks the same way.

## Consequences

- Positive: the chat shows what Claude Code does, and the answer before the process ends.
- Positive: a long run loses no answer. The Session keeps its last 1 MiB, where `result` stands.
- Positive: any other client of the API can read a prompt's run as it comes.
- Negative / trade-offs: a client that reads slower than Claude Code prints may miss lines from the
  middle of a run. It must skip a line that is cut.
- Negative / trade-offs: a run whose page closed stays in the list of Sessions until a client takes
  its exit, as today.
- Negative / trade-offs: each suggestion is one more request to the model and counts toward the
  user's limits.
- Negative / trade-offs: a prompt sent right after an answer waits up to about two seconds, until
  the suggestion came or failed.
- Follow-ups: going on with a run after a reload of the page.

## Enforcement

Tests of `brood-api` in `crates/brood-api/tests/api.rs` will cite this ADR with a `Verifies:`
marker. They check:

- a detached prompt is answered with its Session while it runs, and its lines arrive over
  `.../process` before it ends;
- a run that prints more than 4 MiB still delivers its last line;
- a prompt without `detach` answers as before;
- a detached run's lines and exit reach the collector.

**Not mechanically decidable:** clauses 5 to 7. No test of this repository runs the page's script.
The review of a change to the chat checks them.
