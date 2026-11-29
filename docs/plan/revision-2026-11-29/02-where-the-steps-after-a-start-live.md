# Ticket: Decide where the steps after a start live, which `brood up` and the API's start share

## What to build

A decision with the maintainer, recorded as a `proposed` ADR, on where the code lives that joins
`brood-core` and `brood-client` for both UIs. Today:

- `brood up` in `crates/brood-cli/src/main.rs` and the start stream in
  `crates/brood-api/src/lib.rs` each open the tunnel, install Claude Code, run the create commands,
  mark them done, and run the start command, in two copies of the same steps;
- the lifecycle runner lives in `brood-api`, the crate of the local HTTP API, and `brood up`
  calls `brood_api::lifecycle::run`, though it serves no HTTP.

ARC-crates-with-local-api leaves the modules inside each crate out of scope, so no ADR decides
this shape. The choices to weigh include:

- one function in `brood-api` that both call, its name saying it serves both UIs;
- a module of `brood-cli`'s library side, or a new crate below both, which clause 5 of
  ARC-crates-with-local-api would have to admit by a superseding ADR;
- leaving the copies, with the cost named.

Found by the design revision of the spec nuc-definitions. The evidence: in scope, 800c306 (the
lifecycle commands and the marker) changed both copies alike. Before the spec, 5e16ed5 and 5b87fbd
(the native install of Claude Code and its review fix) did the same.

## Acceptance criteria

- [ ] Given the choices above, when the maintainer decides, then a `proposed` ADR records the
  decision, its forces, and the alternatives, through the `propose-adr` skill.
- [ ] Given the decision, when the ADR is proposed, then a follow-up ticket for its implementation
  is filed beside this one, or this ticket closes with the reason the copies stay.

## Read first

- Touches: `crates/brood-cli/src/main.rs`, `crates/brood-api/src/lib.rs`,
  `crates/brood-api/src/lifecycle.rs`, `docs/adr/`
- ARC-crates-with-local-api; SEC-lifecycle-and-host-commands §6;
  OPS-claude-installed-by-official-installer.

## Blocked by

- None (can start immediately)

## Mode

with the human: it takes a structural decision, and `docs/adr/` stays with the maintainer
(OPS-agents-work-tickets-in-parallel §6).
