# Ticket: brood shell opens an interactive terminal through the Brood Server

## What to build

The Brood Server opens a pseudo-terminal running the user's login shell and streams it in both
directions over gRPC, with resizes. `brood shell <container>` puts the local terminal in raw mode
and connects it.

## Acceptance criteria

- [ ] Given a running container, when the user runs `brood shell <container>` and types
  `echo $TERM`, then the output appears and the shell runs as the container's user.
- [ ] Given an open shell, when the local terminal is resized, then `stty size` in the shell shows
  the new size.
- [ ] Given an open shell, when the user exits the shell, then `brood shell` ends with the shell's
  exit status.

Tested by: an integration test drives the terminal service against a real container.

## Read first

- Touches: `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`,
  `crates/brood-cli/`
- G-6 of the specification. Glossary: Brood Server, Exec Tunnel.
- The golden path and test pattern that ticket 01 names in `docs/ARCHITECTURE.md`.

## Blocked by

- docs/plan/workspaces-and-agents/01-exec-tunnel-tracer-bullet.md

## Mode

with the human: it extends the protocol in `brood-proto`, which
OPS-agents-work-tickets-in-parallel never works unattended.
