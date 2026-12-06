# Ticket: Watch a Session without taking it over

## What to build

- An attach carries whether it writes or watches.
- A watcher receives the kept output and then the output as it comes. Its input, resizes, and
  signals are refused, and it takes nothing over.
- A watcher that falls behind loses its attach; the writer goes on.
- Every client attached receives the exit; the first receipt lets the Session go.
- The list counts the watchers.
- `brood attach --watch <id>` watches; in a terminal it shows the Session at the writer's size.
- The UI's Sessions tab offers "Watch" beside "Open", and the local API's terminal and process
  WebSockets take `watch=true`.

## Acceptance criteria

- [ ] Given a Session a client writes to, when a second client watches it, then both receive the
  same output, and the writer stays attached.
- [ ] Given a watcher, when it sends input, then the Session does not receive it.
- [ ] Given a watcher that reads nothing, when the Session writes more than the watcher's channel
  holds, then the watcher loses its attach, and the writer receives every byte.
- [ ] Given a Session with a writer and a watcher, when its process exits, then both receive the
  exit.
- [ ] `brood sessions` shows the number of watchers. The UI watches a Session; its view takes no
  keys.

## Read first

- Touches: `crates/brood-proto/`, `crates/brood-server/src/sessions.rs`,
  `crates/brood-server/src/terminal.rs`, `crates/brood-server/src/process.rs`,
  `crates/brood-client/`, `crates/brood-cli/`, `crates/brood-api/`, `docs/API.md`, `README.md`,
  `docs/ARCHITECTURE.md`
- API-sessions-with-watchers §3, §4, §6, §8.
- G-18 of the specification.
- Seam: `crates/brood-client/tests/sessions.rs`.

## Blocked by

- docs/plan/sessions-and-ports/01-end-a-session-and-choose-detach-keys.md

## Mode

with the human: it changes the protocol in `brood-proto`.
