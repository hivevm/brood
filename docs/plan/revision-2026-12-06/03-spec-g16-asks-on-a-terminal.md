# Ticket: G-16 says that brood rm asks on a terminal and refuses elsewhere

## What to build

G-16 reads: "Where Sessions run, it shall ask first, unless the user passes `--force`." The
system asks only where `brood rm` has a terminal on its input. Without one, as from a script or
an agent, it refuses and names `--force`. Only `--force` removes then. The UI asks in a dialog,
and the API answers `409` with the Sessions, unless `force=true` is given.

Drafted change of `docs/SPECIFICATION.md`, for the human to decide:

> 16. **G-16** — When a user runs `brood rm <name>` or removes a Workspace in the UI, the system
>     shall remove its container with every Session and keep its clone. Where Sessions run, it
>     shall ask first on a terminal or in the UI, and refuse elsewhere, unless the user passes
>     `--force`.

The change moves no accepted ADR. The tests that cite G-16 hold as they are: the engine test of
`git_sources.rs` refuses without a terminal, and the API test answers `409`.

## Acceptance criteria

- [ ] Given the maintainer's decision, when the specification changes, then G-16 reads as above
  or as the maintainer words it, and `scripts/check-all.sh` passes.

## Read first

- Touches: `docs/SPECIFICATION.md`
- NUC-documents-are-fixed §2: the specification is the human's.

## Blocked by

- None (can start immediately)

## Mode

with the human: the specification is the maintainer's to change
(OPS-agents-work-tickets-in-parallel §6).
