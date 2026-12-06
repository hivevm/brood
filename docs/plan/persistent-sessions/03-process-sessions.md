# Ticket: Headless processes are Sessions, interrupted by Ctrl-C and collected after a detach

## What to build

`brood exec` and `brood claude -p` start a process Session and attach to it. While attached they
behave as today and end with the command's status. Ctrl-C sends `SIGINT` to the Session. A
detach leaves the process running. `brood attach <id>` later prints the kept output of standard
output and standard error to `brood`'s own, and ends with the exit status once the process has
exited.

## Acceptance criteria

- [ ] Given `brood exec -- sh -c 'echo out; echo err >&2; exit 3'`, when it runs attached, then
  `out` reaches standard output, `err` standard error, and `brood` ends with 3, as today.
- [ ] Given an attached process Session, when the user presses Ctrl-C, then the process group
  receives `SIGINT` and `brood` ends with the command's status.
- [ ] Given an attached process Session, when `brood` receives `SIGTERM` or loses its tunnel,
  then the process keeps running, and `brood` printed the Session's id and `brood attach <id>`.
- [ ] Given a process that exited while no client was attached, when the user runs
  `brood attach <id>`, then `brood` prints its kept output to the matching streams and ends with
  its exit status, and the Session is gone from `brood sessions` afterwards.
- [ ] Given a running process Session, when a client attaches, then it receives the kept output,
  then the output as it comes, and the input of `brood` reaches the process.
- [ ] Given `brood claude -p "<prompt>"` detached and attached again after Claude Code ended,
  then `brood` prints its result and ends with its status.

## Read first

- Touches: `crates/brood-proto/`, `crates/brood-server/src/process.rs`, `crates/brood-client/`,
  `crates/brood-client/src/claude.rs`, `crates/brood-cli/src/main.rs`,
  `crates/brood-client/tests/files_processes.rs`, `crates/brood-cli/tests/claude.rs`,
  `docs/ARCHITECTURE.md`, `docs/API.md`, `README.md`
- API-sessions-outlive-their-client, clauses 1 to 8.
- G-7, G-8, G-14, G-15 of the specification. Glossary: Session.
- *How it runs*, the files and processes services, in `docs/ARCHITECTURE.md`.
- Seam: the Handshake test pattern, as `crates/brood-client/tests/files_processes.rs` uses it.

## Blocked by

- docs/plan/persistent-sessions/02-terminal-sessions.md

## Mode

with the human: it extends the protocol in `brood-proto`, which OPS-agents-work-tickets-in-parallel
never works unattended.
