# Ticket: the export's claim of a Session started by a headless prompt is released

## What to build

A `POST` of a prompt to the Claude Code endpoint without `detach` claims the Session for the
export by the bare `claim()` of `telemetry`, not by the guard `Claim`. The claim is released only
on the Session's exit. Where the HTTP client goes away, or the Session is taken over or ends
without an exit, the Session runs on and the claim stays. The look for Sessions passes a claimed
Session by, so the rest of its output is never exported.

A test of the API shows whether this holds. Where it does, the endpoint takes the guard, and the
claim is released whatever ends the watch, so that the look for Sessions takes the Session up.

## Acceptance criteria

- [ ] Given a collector and a headless prompt whose client leaves before the Session ends, when the
      Session writes on, then its later output reaches the collector.
- [ ] Given the test above, when the fix is undone, then the test fails.

## Read first

- Touches: `crates/brood-api/src/lib.rs` (the Claude Code endpoint),
  `crates/brood-api/src/telemetry.rs`, `crates/brood-api/tests/api.rs`
- API-chat-on-one-open-claude §4, OPS-one-collector-shown-per-signal; `docs/CONVENTIONS.md`, *A
  test waits for the state it reads next*

## Blocked by

- None (can start immediately)

## Mode

with the human: the test's seam, a client that leaves mid-Session, may need a fake engine's
Session that outlives a request.
