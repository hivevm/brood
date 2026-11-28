# Ticket: The Exec Tunnel survives a 10-minute idle period

## What to build

A test that holds an Exec Tunnel open and idle for ten minutes and then completes a call, run
against a real engine. Too slow to gate a push, it runs as a scheduled workflow of its own. Where
the tunnel drops, the ticket finds why and fixes it, for example with HTTP/2 keep-alive.

## Acceptance criteria

- [ ] Given an open Exec Tunnel, when it stays idle for ten minutes, then the next `Ping` succeeds
  on the same tunnel without a reconnect.
- [ ] Given the workflow of the test, when its weekly schedule fires or a human starts it, then it
  runs against the runner's Docker and reports the result.

## Read first

- Touches: `crates/brood-client/`, `crates/brood-core/`, `.github/workflows/`
- Q-3 of the specification.
- The integration test of ticket 01, which this test copies.

## Blocked by

- docs/plan/workspaces-and-agents/01-exec-tunnel-tracer-bullet.md

## Mode

with the human: a fix, if one is needed, changes the Exec Tunnel, which
OPS-agents-work-tickets-in-parallel never works unattended.
