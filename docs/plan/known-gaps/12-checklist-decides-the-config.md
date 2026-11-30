# Ticket: Q-4's checklist decides that a derived image keeps its base's entrypoint and command

## What to build

The checklist test compares the derived image's entrypoint and command with its base's. The base it
uses sets neither, so both sides are empty and the comparison decides nothing; only the environment
carries the check. A base with a command, or a second definition, makes the checklist say what Q-4
asks on Docker and Podman.

Found in the review of the ticket work of the design revision (#23).

## Acceptance criteria

- [ ] Given the checklist test, when it runs on Docker and on rootful and rootless Podman, then it
  compares a base command that is not empty, and finds it kept.
- [ ] Given the workflows `checks.yml` and `podman.yml`, when they run, then the test passes in each
  within their timeouts.

## Read first

- Touches: `crates/brood-cli/tests/workspaces.rs`
- ARC-host-ids-under-every-engine §8; Q-4.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the checklist test decides it in CI;
- its scope is one test, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: after two red runs of the jobs that run it, the session leaves its state here and hands
  off.
