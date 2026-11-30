# Ticket: The IDs script gives a home to the new IDs only where it is the user's own

## What to build

The script that gives the remote user the host user's IDs runs `chown -R` on the user's home. An
image whose user's home is a shared system path, such as `/usr/src/app` or `/opt/x`, would give all
of it to the user and clear setuid bits under it. Whether the script limits the change to homes
under `/home` and `/root`, or to files the old IDs owned, is a decision.

Found in the review of ticket 05 of nuc-definitions (#21).

## Acceptance criteria

- [ ] Given the maintainer's decision, when it is recorded, then a `proposed` ADR that supersedes
  ARC- host-ids-under-every-engine states it, or this ticket closes with the reason the script
  stays.
- [ ] Given the decision taken, when the script runs on a copy of `/etc/passwd` with a home outside
  `/home`, then a test decides what it changes.

## Read first

- Touches: `crates/brood-core/src/ids.rs`
- ARC-host-ids-under-every-engine §4.

## Blocked by

- None (can start immediately)

## Mode

with the human: it changes clause 4 of an accepted ADR, which a superseding ADR decides.
