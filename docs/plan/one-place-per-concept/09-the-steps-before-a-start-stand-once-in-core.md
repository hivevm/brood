# Ticket: the steps before a start stand once in brood-core

## What to build

The CLI (`StartOptions::asked`, `up`, `rebuild`) and the API (`run_start_steps`) each settle a
start's options: they parse the logins and git, read the settings by `settings::Kept::read`, take
`settings::Kept::start`, build `Wanted`, and choose between `workspace::start` and
`rebuild::rebuild`. The copies differ in the host ports, the pin of a host command, the conflict of
the logins and the shared logins, the collector, and the mask of Claude Code.

`brood-core` holds one function from the asked options to the call of a start or a rebuild, as the
ADR of ticket 04 decides. The CLI and the API parse and call it, and `after_start` follows as
today. Each drift is settled as that ADR says.

Evidence: 74 commits touch both UIs' entry files; 272b28cb, ea366b43, 1639d502, and f16b6eed each
landed a start option twice; the API lacks the host ports (ticket 03).

## Acceptance criteria

- [ ] Given the start and rebuild tests of the CLI, the API, and the page, when the change lands,
      then they pass unchanged, or each test changed names the drift the ADR settles.
- [ ] Given each option of a start, when it is given by the CLI and by the API, then one test per
      option shows that both hand the same request to the start or the rebuild, as the fake
      `Backend` records it.
- [ ] Given the CLI and the API, when the change lands, then neither calls
      `settings::Kept::start`, `workspace::start`, or `rebuild::rebuild` for a start but through
      the one function.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/rebuild.rs`,
  `crates/brood-core/src/kept.rs`, `crates/brood-cli/src/main.rs`, `crates/brood-api/src/lib.rs`
- The ADR of ticket 04; ARC-start-steps-in-one-place; `docs/CONVENTIONS.md`, *A start option or
  refusal has a test per source*

## Blocked by

- docs/plan/one-place-per-concept/04-propose-the-steps-before-a-start-and-of-a-removal-in-core.md

## Mode

with the human: it settles drifts that a user of one UI meets, and moves the interface both UIs
share.
