# Ticket: the export watches a Session by one function that leaves its exit

## What to build

Three places of `brood-api` claim and watch a process Session for the export of telemetry: the claim
of a detached Session in `crates/brood-api/src/lib.rs` (about line 2000), the headless prompt of the
Claude Code endpoint (about line 1926), and the look for Sessions in
`crates/brood-api/src/telemetry.rs` (about line 1042). The detached claim and the look for Sessions
each call `watch_process`, then `leave_exit`, then `send_process`. The headless prompt reads its own
process under the guard `Claim`. `leave_exit` of `brood-client`
is a switch set after the watcher exists, and a watcher without it confirms the exit, so that the
Brood Server lets the Session go.

One function of `telemetry` claims and watches a Session for the export. Both watchers call it.
`claim()` leaves the module's interface. A watcher of
the export so cannot confirm an exit, and no claim outlives its watch.

Evidence: ed91067f. The look for Sessions watched without `leave_exit`, took the exit of the
chat's detached Session, and the client that attached after it was refused, against
API-chat-on-one-open-claude §4. It took the ticket of the flaky collector tests to find it.

## Acceptance criteria

- [ ] Given the test of ed91067f, when the change lands, then it passes unchanged.
- [ ] Given `brood-api`, when the change lands, then `send_process` and `leave_exit` are called in
      that one function alone.
- [ ] Given the test of ticket 02, when the change lands, then it passes, changed only where it
      counts the copies of a line.
- [ ] Given a headless prompt whose client left, when the look for Sessions takes it up, then each
      line reaches the collector once, and `a_headless_prompt_whose_client_left_is_sent_on` asks
      once.

## Read first

- Touches: `crates/brood-api/src/lib.rs`, `crates/brood-api/src/telemetry.rs`
- API-chat-on-one-open-claude §4, API-sessions-resume-where-stopped §6,
  OPS-one-collector-shown-per-signal

## Blocked by

- docs/plan/one-place-per-concept/02-a-chats-telemetry-claim-is-released.md

## Mode

with the human: whether `brood-client` offers a watcher that leaves the exit from its start, in
place of the switch, widens the client's interface.
