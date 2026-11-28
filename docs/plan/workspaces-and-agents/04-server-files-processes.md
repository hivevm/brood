# Ticket: The Brood Server reads and writes files and runs processes

## What to build

Two services of the Brood Server: files, which reads, writes, and lists paths in the Workspace;
and processes, which starts a command, streams its output, reports its exit status, and stops it.
`brood exec <container> -- <command>` shows the processes service from the CLI.

## Acceptance criteria

- [ ] Given a running container, when a client writes a file and reads it back, then the content
  matches, and a listing of its directory shows it.
- [ ] Given a running container, when a client starts `sh -c 'echo out; echo err >&2; exit 3'`,
  then it receives both lines on their streams and the exit status 3.
- [ ] Given a running process, when the client stops it, then the process ends and the client
  receives its status.
- [ ] Given a path outside the container's file system root, when a client reads it, then the
  server returns an error, not a file of the host.

Tested by: unit tests cover both services in process, and an integration test covers them against a
real container.

## Read first

- Touches: `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`,
  `crates/brood-cli/`
- G-7 of the specification.
- The golden path and test pattern that ticket 01 names in `docs/ARCHITECTURE.md`.

## Blocked by

- docs/plan/workspaces-and-agents/01-exec-tunnel-tracer-bullet.md

## Mode

with the human: it extends the protocol in `brood-proto`, which
OPS-agents-work-tickets-in-parallel never works unattended.
