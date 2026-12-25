# Ticket: propose one rule for a host path, as the kernel resolves it

## What to build

A `proposed` ADR through `propose-adr`. Every host path Brood judges or names resolves as the
kernel resolves it: links first, then `..`. This covers the home's rule, a clone target, the start
preview, and the mounts. One module of `brood-core` does it. It reads within the budget of
API-host-folder-reads-bounded. Today `claude::resolved` drops `..` by text first, and
`git::host_parent` follows links in order. 1f7a9799 kept the two rules apart without an ADR. The
ADR revises ARC-workspace-paths-and-clone-targets or SEC-home-reached-by-named-folders, whichever
the human names. It cites what ticket 01 found the engines bind.

Evidence: 1f7a9799, 97074bff, 431d64a4, and the deleted backlog entry on a new clone folder after a
link and dots.

## Acceptance criteria

- [ ] Given the ADR, when the human reads it, then it names the one rule, the module, the callers,
      and the tests that decide each.
- [ ] Given `scripts/sensor-plain-rules.sh --require` on the ADR, when it runs, then it passes.

## Read first

- Touches: `docs/adr/`
- SEC-home-reached-by-named-folders, ARC-workspace-paths-and-clone-targets,
  API-host-folder-reads-bounded; the hand-off of ticket 01

## Blocked by

- docs/plan/one-place-per-concept/01-a-mount-through-a-link-and-dots-on-each-engine.md

## Mode

with the human: an ADR (OPS-agents-work-tickets-in-parallel §6).
