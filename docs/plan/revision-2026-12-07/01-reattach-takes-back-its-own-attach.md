# Ticket: A reattach takes back its own stale attach, and only its own

## What to build

A `brood` whose tunnel broke attaches to the same Session again (G-19). Where the Brood Server
still counts the old, dead attach as the writer, the reattach today cannot tell it from another
client that took the Session over. It waits through all 30 seconds of tries, then leaves and
says the writer may be its own old connection. The user then has to run `brood attach <id>` by
hand, which is the throw-out G-19 exists to prevent.

An attach to write carries an identity of the client, chosen once per run of `brood` or per view
of the UI. A reattach with the same identity takes the Session back from its own old attach at
once. A reattach whose Session another identity writes to still takes nothing back, as the
review of PR #35 asked.

Evidence: the second review of PR #35 found the reattach leaving where the writer was its own
old connection; the fix in 588f8ba only names the case in the message. The hand-off of PR #35
lists it under *Unsure*.

## Acceptance criteria

- [ ] Given a writer whose tunnel broke while the server still holds its attach, when `brood`
  reattaches, then it writes to the Session again within one try, and the output comes once.
- [ ] Given a writer whose Session another client took over, when its tunnel breaks and it
  reattaches, then it takes nothing back and leaves as taken over, as today.
- [ ] Given a watcher that reattaches, then nothing about writing changes.
- [ ] The tests drive the loops over an in-process server, with a connector the test controls.

## Read first

- Touches: `crates/brood-proto/proto/brood/v1/brood.proto`, `crates/brood-proto/src/lib.rs`,
  `crates/brood-server/src/sessions.rs`, `crates/brood-server/src/terminal.rs`,
  `crates/brood-server/src/process.rs`, `crates/brood-client/src/lib.rs`,
  `crates/brood-cli/src/session.rs`, `crates/brood-api/src/lib.rs`, `docs/ARCHITECTURE.md`
- API-sessions-with-watchers §3, §4, §9; G-19 of the specification.
- CONVENTIONS: a loop of `select!` polls only what it may poll again; a change to what a stream
  sends first searches every reader of it.
- Seam: the loops' tests in `crates/brood-cli/src/session.rs`, and
  `crates/brood-client/tests/sessions.rs`.

## Blocked by

- None (can start immediately)

## Mode

with the human: the attach gains a field, so the protocol changes and `PROTOCOL_VERSION` may rise.
The human decides whether the identity is per run of `brood` or per Session, and whether
API-sessions-with-watchers §3 bears a takeover the old writer is never told of.
