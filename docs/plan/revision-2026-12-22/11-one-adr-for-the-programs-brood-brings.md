# Ticket: propose one ADR for the programs Brood brings into a Workspace

## What to build

The design revision of 2026-12-22 found two accepted ADRs that decide one thing for two programs:
OPS-claude-kept-on-host for Claude Code and OPS-gh-installed-without-login for `gh`. The set says in
one sentence: Brood brings Claude Code and `gh` from verified copies cached on the host, apart from
their logins, leaves out the Features that would install them, and starts the Workspace also where
that fails. The module `host_copy` of `brood-core` already serves both.

A `proposed` ADR states that decision whole, through the skill `propose-adr`, and supersedes both.
It decides with the human whether a third program would come in by the same decision.

## Acceptance criteria

- [ ] Given the two ADRs and the code, when the ticket closes, then a `proposed` ADR decides both
      programs by one set of clauses, and the citations in the code and tests can move to it.
- [ ] Given the proposal, when `scripts/check-all.sh` runs, then the index and every citation pass.

## Read first

- Touches: `docs/adr/` (a new ADR, the index)
- `docs/adr/OPS-claude-kept-on-host.md`, `docs/adr/OPS-gh-installed-without-login.md`,
  `crates/brood-core/src/host_copy.rs`, `crates/brood-core/src/gh.rs`,
  `crates/brood-client/src/claude.rs`, `crates/brood-core/src/features.rs`
- The skill `propose-adr`;
  [NUC-adrs-are-named-by-category §4](../../adr/NUC-adrs-are-named-by-category.md)

## Blocked by

- None (can start immediately)

## Mode

with the human: a proposed ADR is accepted by the human alone.
