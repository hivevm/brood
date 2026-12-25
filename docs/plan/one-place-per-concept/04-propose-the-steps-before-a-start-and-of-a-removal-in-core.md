# Ticket: propose that the steps before a start and of a removal stand in brood-core

## What to build

A `proposed` ADR through `propose-adr` that extends ARC-start-steps-in-one-place, or supersedes it.
`brood-core` holds each of these once, and the CLI and the API call it:

- the steps before a start: from the asked options, the record a container keeps, and the
  settings, to the call of a start or a rebuild;
- the steps of a removal: the container, git's volume, the folder or volume of Claude Code's data,
  and `claude-data rm`;
- the guard of running Sessions before a Workspace ends.

The CLI and the API keep parsing and output. The ADR names how each drift between them is settled.
The human decides each:

- host ports: the outcome of ticket 03;
- a conflict of the logins and the shared logins;
- the collector of a start;
- the pin of a host command;
- whether Claude Code is installed at a start;
- how a failed removal of data answers;
- where a removal of data finds the settings file.

The ADR also says where the new function sits beside the steps after a start, which
ARC-start-steps-in-one-place keeps in `brood-api`: whether those move into `brood-core` too, or a
start runs through both crates, and why.

Evidence: the architecture review of 2026-12-25. 74 commits touch both UIs' entry files. bf6426ff
fixed one removal in both. 272b28cb, ea366b43, 1639d502, and f16b6eed each landed a start option
twice.

## Acceptance criteria

- [ ] Given the ADR, when the human reads it, then it names each drift and its settlement, and the
      test by which each UI is seen to call the one function.
- [ ] Given `scripts/sensor-plain-rules.sh --require` on the ADR, when it runs, then it passes.

## Read first

- Touches: `docs/adr/`
- ARC-start-steps-in-one-place, ARC-crates-with-local-api, API-ui-through-local-http-api; the skill
  `propose-adr`

## Blocked by

- docs/plan/one-place-per-concept/03-the-ui-allows-a-git-urls-host-ports-or-says-why-not.md

## Mode

with the human: an ADR (OPS-agents-work-tickets-in-parallel §6).
