# ARC-start-steps-in-one-place: The steps after a start live in one module of brood-api, which brood up and the API's start both call

- **Status:** 🟢 accepted
- **Date:** 2026-11-30
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, `crates/brood-cli/`, every command that starts a Workspace

## Context

After `brood-core` has created or started a Workspace, a start takes the same steps in both UIs:

- it places the Brood Server and opens its tunnel;
- it installs Claude Code where the Workspace lacks it
  ([OPS-claude-installed-by-official-installer](OPS-claude-installed-by-official-installer.md));
- it runs the create commands, marks them done, and runs the start commands
  ([SEC-lifecycle-and-host-commands §3, §6](SEC-lifecycle-and-host-commands.md)).

`brood up` and the start stream of the local API each held a copy of these steps. A change to them
had to reach both copies alike. The lifecycle commands and their marker did so, and so did the
install of Claude Code and its review fix. The steps need `brood-core` and `brood-client`.
`brood-core` must not depend on `brood-client`, and `brood-api` and `brood-cli` depend on both
([ARC-crates-with-local-api §2](ARC-crates-with-local-api.md)). That ADR leaves the modules inside
each crate open.

## Decision

We will keep the steps after a start in one module of `brood-api`, `after_start`, and have
`brood up` and the API's start both call it.

1. **One place.** The module `after_start` of `brood-api` places the Brood Server and opens its
   tunnel. It installs Claude Code where the caller asks for it. It runs the create commands, sets
   the marker, and runs the start commands. Neither `brood-cli` nor the API's start stream keeps
   a copy of these steps.
2. **What differs stays with the caller.** The caller chooses whether Claude Code is installed. It
   chooses how a phase and the keys `placing` and `installing-claude` reach its user. `brood up`
   writes them to standard error, the API sends them as messages of the start stream. The module
   returns the open session and what became of Claude Code.
3. **The lifecycle runner.** The module `lifecycle`, which runs the commands through a session,
   is private to `brood-api` and is reached through `after_start`.

**Out of scope:**

- the forwards a start leaves to `brood forward` and `brood serve`;
- a crate of its own for the steps, which clause 5 of
  [ARC-crates-with-local-api](ARC-crates-with-local-api.md) would have to admit.

## Latitude

None.

## Alternatives considered

- **A crate of its own below `brood-api` and `brood-cli`** — the steps would sit apart from the
  HTTP code. It needs an ADR that supersedes the crate graph of seven, for one module of some
  sixty lines.
- **A module on the library side of `brood-cli`** — `brood-api` must not depend on `brood-cli`
  ([ARC-crates-with-local-api §2](ARC-crates-with-local-api.md)).
- **Leave the two copies** — each change to the steps lands twice, and a fix to one copy can miss
  the other.

## Sources / Prior art

- The design revision of the spec nuc-definitions, whose ticket found the two copies.

## Consequences

- Positive: a change to the steps after a start reaches both UIs in one place.
- Negative / trade-offs: `brood up` calls into the crate of the local API, though it serves no
  HTTP. The module's name says that it serves both.
- Negative / trade-offs: `brood up` now reports `placing` on standard error, as the API always
  did.

## Enforcement

**Not mechanically decidable:** a copy of the steps written again in a caller compiles and passes
every test. The review checks that `brood-cli` and the API's start stream call `after_start` and
open no tunnel of their own for a start.
