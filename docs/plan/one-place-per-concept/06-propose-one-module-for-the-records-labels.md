# Ticket: propose that one module writes and reads the labels of a Workspace's record

## What to build

A `proposed` ADR through `propose-adr`, or a revision of
ARC-workspaces-recorded-as-container-labels. One module of `brood-core` writes and reads every label
of a Workspace's record. `Kept` holds every choice the record keeps, its app ports and its
collector's port included. The list of Workspaces and the API read only through it. A test decides
that no other module names a label's key.

Evidence: 15 label constants stand in 8 modules. The list of Workspaces reads three labels again
beside `Kept::listed`. The API reads four labels outside `Kept`. The rule by which an old
container's display is trusted is written twice. a3e502bf ("brood.logins was read by three
rules") and 815c673a are the history.

## Acceptance criteria

- [ ] Given the ADR, when the human reads it, then it names the module, what it holds, and the test
      that decides it.
- [ ] Given `scripts/sensor-plain-rules.sh --require` on the ADR, when it runs, then it passes.

## Read first

- Touches: `docs/adr/`
- ARC-workspaces-recorded-as-container-labels; `crates/brood-core/src/kept.rs`

## Blocked by

- None (can start immediately)

## Mode

with the human: an ADR (OPS-agents-work-tickets-in-parallel §6).
