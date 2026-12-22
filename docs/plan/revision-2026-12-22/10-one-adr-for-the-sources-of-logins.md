# Ticket: propose one ADR for the sources of logins, trusted sources included

## What to build

The design revision of 2026-12-22 read the accepted ADRs on logins against the system:

- SEC-logins-given-by-trusted-sources defines a trusted entry's choice, in its clauses 2, 4, and 5,
  by the grammar of an ADR superseded twice since. That grammar has no source per
  program, such as `host:claude,work:gh`, which the code accepts for a trusted entry.
- SEC-logins-sourced-per-program decides the source per program; the keys `logins.*` stand in
  API-settings-hold-without-restart.
- SEC-selinux-off-and-no-relabel, SEC-host-display-for-workspace, API-ui-through-local-http-api, and
  OPS-agents-work-tickets-in-parallel cite that superseded ADR too.

The set says in one sentence: each program's login comes from one source per new Workspace, the
host, a profile, or none; the call chooses it, else `logins.default` for a local folder or
`logins.trusted` for a recorded clone of a trusted Git URL, and no other path to a login reaches the
Workspace.

A `proposed` ADR states that decision whole, through the skill `propose-adr`, and supersedes
SEC-logins-sourced-per-program and SEC-logins-given-by-trusted-sources.

## Acceptance criteria

- [ ] Given the ADRs and the code, when the ticket closes, then a `proposed` ADR decides the choice
      of a trusted entry by the grammar the code reads, and cites no superseded ADR.
- [ ] Given the proposal, when `scripts/check-all.sh` runs, then the index and every citation pass.

## Read first

- Touches: `docs/adr/` (a new ADR, the index)
- `docs/adr/SEC-logins-sourced-per-program.md`, `docs/adr/SEC-logins-given-by-trusted-sources.md`,
  `docs/adr/API-settings-hold-without-restart.md`, `crates/brood-core/src/profiles.rs`,
  `crates/brood-core/src/trust.rs`
- The skill `propose-adr`;
  [NUC-adrs-are-named-by-category §4](../../adr/NUC-adrs-are-named-by-category.md)

## Blocked by

- docs/plan/revision-2026-12-22/01-specification-telemetry-and-logins.md

## Mode

with the human: a proposed ADR is accepted by the human alone.
