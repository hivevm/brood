# Ticket: Decide where the code departs from three accepted ADRs, and record it

## What to build

PR #35 landed behaviour that three accepted ADRs do not state, or state otherwise. An accepted
ADR is binding, so either a superseding ADR records each departure, through `propose-adr`, or the
code returns to the ADR. The human decides which, departure by departure.

- ARC-host-daemon-holds-forwards §2 names `brood up` and `brood forward` as the commands that
  start the daemon. `brood serve` starts it too. A daemon of another version is stopped before
  this version's starts, which no clause says.
- API-ports-found-and-forwarded §8 says `brood serve` holds the forwards itself where no daemon
  runs. After `brood daemon stop`, a `brood serve` that started one shows no forward and holds
  none.
- API-ports-found-and-forwarded §3 counts a bound UDP port on any address. The Brood Server
  leaves out the ports in the container's ephemeral range.
- API-ports-found-and-forwarded §5 forwards every found port. A Workspace on the host's own
  network gets none.
- API-sessions-with-watchers §4 sends what the server kept on each attach. An attach now names in
  `after` the output the client had, and the server sends `from` and leaves that output out.
  Ticket 03 of sessions-and-ports said it touched no protocol.

The shape of the holders is part of the decision. Three commands hold forwards: the daemon,
`brood serve` where the daemon does not start, and `brood forward` likewise. One option leaves
the daemon the only holder, with `serve` and `forward` showing its forwards. The `Holder` of
every Workspace then belongs beside the daemon rather than in the API's crate.

Evidence: the reviews of PR #35 found holders contending three times. `serve` and the daemon held
the same ports; `serve` took over ports a restarted daemon needed; under the host's network a
holder found its own listeners. The hand-off of PR #35 lists every departure above under
*Unsure*.

## Acceptance criteria

- [ ] Given each departure above, when the human has decided it, then a `proposed` ADR records
  it and supersedes the clause, or a ticket returns the code to the ADR.
- [ ] Given the decision on the holders, then `docs/ARCHITECTURE.md` describes the holders as
  they stand.

## Read first

- Touches: `docs/adr/`, `crates/brood-cli/src/main.rs`, `crates/brood-cli/src/daemon.rs`,
  `crates/brood-api/src/lib.rs`, `crates/brood-server/src/ports.rs`,
  `crates/brood-server/src/sessions.rs`
- ARC-host-daemon-holds-forwards, API-ports-found-and-forwarded, API-sessions-with-watchers, in
  full; ARC-crates-with-local-api.
- The skill `propose-adr`; the record's mechanics in `docs/adr/README.md`.

## Blocked by

- None (can start immediately)

## Mode

with the human: each item is a decision on an accepted ADR, which the human takes.
