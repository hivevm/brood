# Ticket: Terminals are Sessions that the user detaches from and attaches to again

## What to build

`brood shell` and the interactive `brood claude` start a Session in the Brood Server and attach
to it. Ctrl-P Ctrl-Q, a closed terminal, or a lost tunnel detaches without a signal to the
Session. `brood sessions` lists the Sessions of the current Workspace, and `brood attach <id>`
brings one back with its last 1 MiB of output and a redraw by `SIGWINCH`. An attach to an
attached Session takes it over and tells the earlier client. First, the type `Session` of
`brood-client`, a connection, takes another name, in a commit of its own.

## Acceptance criteria

- [ ] Given an attached shell Session, when the client's connection drops, then the shell's
  process receives no signal and keeps running.
- [ ] Given a shell that ran `echo marker` while no client was attached, when a client attaches,
  then it first receives the kept output with `marker`, then the shell's new output.
- [ ] Given a Session whose output exceeded 1 MiB, when a client attaches, then it receives the
  last 1 MiB.
- [ ] Given a terminal Session, when a client attaches with its size, then the terminal takes that
  size and its foreground process group receives `SIGWINCH`.
- [ ] Given a Session attached by client A, when client B attaches, then A is told that another
  client took it over and B drives the Session.
- [ ] Given a shell that exits while no client is attached, when a client attaches, then it
  receives the kept output and the exit status, and the Session is gone from the list afterwards.
- [ ] Given input `Ctrl-P Ctrl-Q`, then the CLI detaches and prints the Session's id and
  `brood attach <id>`. Given `Ctrl-P` and another key, then both keys reach the Session.
- [ ] Given two Sessions in the current Workspace, when the user runs `brood sessions`, then it
  lists each with its id, kind, command, start time, attached or not, and state.
- [ ] Given a real container, when the user detaches from `brood shell`, runs `brood attach <id>`,
  and types `echo $$`, then the shell's process id is the one from before.
- [ ] Brood's own steps after a start run as bound processes and end with their call, as before.
- [ ] Given a running Session, when the user runs `brood restart-server`, then `brood` names the
  Session, and its process ends with the old server. The `stop` mode of ticket 01 sends `SIGTERM`
  to the server alone, so the server ends its Sessions' process groups on `SIGTERM`.
- [ ] Given a shell whose process the server has reaped, when its client detaches, then the server
  sends no signal to its former process group, whose id another process may have taken.

## Read first

- Touches: `crates/brood-proto/`, `crates/brood-server/src/terminal.rs`,
  `crates/brood-server/src/lib.rs`, `crates/brood-server/src/daemon.rs`, `crates/brood-client/`,
  `crates/brood-api/src/after_start.rs`, `crates/brood-api/src/lib.rs`,
  `crates/brood-cli/src/main.rs`,
  `crates/brood-client/tests/terminal.rs`, `docs/ARCHITECTURE.md`, `docs/API.md`, `README.md`
- API-sessions-outlive-their-client, all of it; API-server-outlives-its-tunnel.
- G-6, G-8, G-14, G-15 of the specification. Glossary: Session.
- *How it runs*, `brood shell`, in `docs/ARCHITECTURE.md`.
- Seam: the Handshake test pattern, as `crates/brood-client/tests/terminal.rs` uses it; a unit
  test of the detach keys; an `#[ignore]` integration test in `crates/brood-cli/tests/`.

## Blocked by

- docs/plan/persistent-sessions/01-server-outlives-its-tunnel.md

## Mode

with the human: it extends the protocol in `brood-proto`, which OPS-agents-work-tickets-in-parallel
never works unattended.
