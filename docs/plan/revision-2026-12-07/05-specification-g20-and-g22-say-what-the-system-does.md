# Ticket: G-20 and G-22 say what the system does

## What to build

A drafted change of the specification. The specification is the human's; this ticket proposes
wording, and the human lands it or declines it.

G-20 says the system serves every TCP or UDP port a process in a running Workspace listens on.
It does not serve a UDP port in the container's ephemeral range, which a client's socket takes.
It does not serve a found port of a Workspace on the host's own network either. `forwardPorts`
still names either. Proposed wording, if ticket 04 keeps both:

> **G-20** — When a process in a running Workspace listens on a TCP port, or binds a UDP port
> outside the container's ephemeral range, the system shall serve it on the host's loopback,
> under the attributes `portsAttributes` gives it, unless its `onAutoForward` is `ignore` or the
> Workspace runs on the host's network.

G-22 says the system removes the folders no running Brood Server uses. It keeps a folder whose
binary arrived in the last ten minutes, so that a placement under way keeps its own. Two versions
of `brood` in use place and remove each other's folders, an upload each time. Proposed wording:

> **G-22** — When Brood places or starts the Brood Server of a version, the system shall remove
> the folders of other builds under `/opt/brood/` that no running Brood Server uses and that
> arrived more than ten minutes before.

## Acceptance criteria

- [ ] Given the human's decision, then `docs/SPECIFICATION.md` reads as decided, and each
  accepted ADR the change moves is named in the change.
- [ ] Given G-20 changed, then the tests that cite it still decide its text.

## Read first

- Touches: `docs/SPECIFICATION.md`
- API-ports-found-and-forwarded §3, §5; SEC-server-placed-by-digest; NUC-documents-are-fixed §2.

## Blocked by

- docs/plan/revision-2026-12-07/04-record-the-departures-from-three-adrs.md

## Mode

with the human: the specification is the human's (NUC-documents-are-fixed §2).
