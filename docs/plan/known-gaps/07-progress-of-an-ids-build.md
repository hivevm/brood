# Ticket: A build that only gives the remote user the host user's IDs reports its phase

## What to build

Where a definition has no Features but the remote user takes the host user's IDs, Brood builds a
derived image without a phase, so the user sees a silent pause. The build reports a phase of its
own, in the CLI and in the API's start stream.

Found in the review of ticket 05 of nuc-definitions (#21).

## Acceptance criteria

- [ ] Given a definition without Features and IDs to take, when `brood up` builds the image, then it
  reports a phase before the build, and none where the image exists.
- [ ] Given the API's start, when it builds such an image, then the stream carries the phase, and
  `docs/API.md` lists it.

## Read first

- Touches: `crates/brood-core/src/features.rs`, `crates/brood-core/src/workspace.rs`, `docs/API.md`
- ARC-host-ids-under-every-engine §6.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- a test on the fake Backend decides the phase;
- its scope is one phase, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: where the phase changes the API's documented stream in a way a client could break on,
  the session leaves its state here and hands off.
