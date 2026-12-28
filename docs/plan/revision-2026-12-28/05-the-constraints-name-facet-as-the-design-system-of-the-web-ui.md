# Ticket: the constraints name facet as the design system of the web UI

## What to build

A drafted change of the specification (NUC-documents-are-fixed §2), which the human lands or
declines.

On 2026-12-28 the maintainer decided that hivevm/facet becomes the design system of several hivevm
projects, Brood's web UI among them. The proposed ADR ARC-web-ui-controls-from-facet decides how
Brood takes it up. Its *Context* says that no goal of the specification asks for it, since the
reason lies beyond Brood. The ADR's hand-off of 2026-12-28 named this under *Unsure*. The
*Constraints* of `docs/SPECIFICATION.md` hold what the solution lives with whatever the better
choice is, systems to interoperate with among them. They warn that a constraint not written there is
rediscovered as a rejected alternative in an ADR. The ADR's alternative *The page's own controls, as
before* is that case.

The draft adds one item to *Constraints*, after the item on NUC's Dev Container rules:

> - Web UI: its controls come from hivevm's design system facet, which Brood shares with other
>   hivevm projects
>   ([ARC-web-ui-controls-from-facet](../../adr/ARC-web-ui-controls-from-facet.md)).

In the specification the link reads `adr/ARC-web-ui-controls-from-facet.md`. The item cites the
ADR only once it is accepted. Until then the human may land the item without the citation, or wait
for the acceptance. The change moves no accepted ADR. The *Context* of
ARC-web-ui-controls-from-facet, still proposed, may then cite the constraint in place of "No goal
of the specification asks for it".

The human may also decline. Then the ADR's *Context* stands as it reads.

## Acceptance criteria

- [ ] Given the human's decision, when the change lands, then *Constraints* of
      `docs/SPECIFICATION.md` holds the item in the wording the human chose, or the ticket is
      deleted unlanded.
- [ ] Given the item landed while ARC-web-ui-controls-from-facet is still proposed, when the
      change lands, then the ADR's *Context* names the constraint, in a commit of its own.

## Read first

- Touches: `docs/SPECIFICATION.md`, `docs/adr/ARC-web-ui-controls-from-facet.md`
- `docs/SPECIFICATION.md`, *Constraints*
- NUC-documents-are-fixed §2, NUC-decisions-are-proposed-then-accepted §3 and §4

## Blocked by

- None (can start immediately)

## Mode

with the human: the specification is the human's (NUC-documents-are-fixed §2), and
OPS-agents-work-tickets-in-parallel §6 keeps `docs/SPECIFICATION.md` and `docs/adr/` with the
maintainer.
