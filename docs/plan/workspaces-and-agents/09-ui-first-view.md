# Ticket: brood serve offers the API, and the web UI lists every Workspace and opens its terminal

## What to build

`brood serve` starts a local server on `127.0.0.1` and prints the UI's URL with a one-time token.
It serves the documented HTTP and WebSocket API and, as one client of it, the web UI. Through the
API, the web UI lists every Workspace with name, source, and live state, and opens a terminal of
the one selected. Any other client, such as `curl`, gets the same from the API.

The decisions of API-ui-through-local-http-api bind it. This ticket also decides, as a proposed
ADR that supersedes ARC-crates-with-devcontainer-model, the crate that serves the API and its
place in the crate graph.

## Acceptance criteria

- [ ] Given two running Workspaces, when the user opens the URL `brood serve` printed, then both
  appear with name, source, and state.
- [ ] Given the open UI, when a Workspace stops outside Brood, then its state in the list changes
  within 5 seconds.
- [ ] Given the open UI, when the user selects a running Workspace, then a terminal of it opens,
  takes input, and follows the size of its pane.
- [ ] Given `brood serve`, when a client calls the list endpoint with the token, then it gets the
  Workspaces as `docs/API.md` describes them.
- [ ] Given `brood serve`, when a request comes without the token or from a foreign `Origin`, then
  it is refused with status 401, and the server listens on the loopback address alone.

Tested by: tests of the serving crate call the API in process against a fake Backend, including
the refusals; an integration test opens the terminal's WebSocket against a real container; a test
fetches the web UI and its vendored script and checks the script's checksum.

## Read first

- Touches: `crates/`, `Cargo.toml`, `docs/API.md`
- G-12 of the specification.
- The ADR API-ui-through-local-http-api.
- The ADR ARC-crates-with-devcontainer-model, which the new crate supersedes.

## Blocked by

- None (can start immediately)

## Mode

with the human: the crate graph changes by an ADR the maintainer decides, and the server puts the
engine behind a port of the host.
