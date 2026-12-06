# Ticket: The web UI can start a Git URL whose definition has a host command

## What to build

The API's start takes `allowHostCommand`, which lets `initializeCommand` of a Git URL run on the
host. The web UI cannot set it, so a definition with a host command from a Git URL starts only from
the CLI or the raw API. The UI should offer the choice once the refusal names the command, so that
the user reads it before allowing it.

Found in the hand-off of #20, under *Not built*.

## Acceptance criteria

- [ ] Given a Git URL whose definition has `initializeCommand`, when the user starts it in the web
  UI, then the refusal shows the command, and the UI offers to start it again with
  `allowHostCommand`.
- [ ] Given that offer, when the user declines it, then nothing runs on the host.

## Read first

- Touches: `crates/brood-api/web/app.js`, `crates/brood-api/src/lib.rs`,
  `crates/brood-api/tests/api.rs`
- SEC-lifecycle-and-host-commands §4; API-ui-through-local-http-api.

## Blocked by

- None (can start immediately)

## Mode

with the human: what the UI shows before a command runs on the host is a decision of security
(SEC-lifecycle-and-host-commands), and the UI's wording is the maintainer's.
