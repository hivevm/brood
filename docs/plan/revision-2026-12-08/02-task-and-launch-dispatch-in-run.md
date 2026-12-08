# Ticket: The CLI and the API run tasks and launch configurations through one function

## What to build

The dispatch of a task, a launch configuration, or a compound is written twice: in `brood task`
and `brood launch` (`crates/brood-cli/src/main.rs`) and in `run_request` of
`crates/brood-api/src/lib.rs`. Both expand a compound, call `prepare_launch`, match `Launched`,
start detached, and wait for `serverReadyAction`. So is the building of `Values`. The review of
#48 found that a compound's addresses were not waited for; 20a29dd fixed it in the CLI's copy
alone, and had to add a field to both `Values`.

The orchestration moves into `brood_api::run`, which API-vscode-tasks-and-launch-run §7 names as
shared by the CLI, the API, and the UI. A constructor of `Values` hides its fields.

## Acceptance criteria

- [ ] Given a compound whose parts name addresses, when it runs through the API, then the API waits
  for each address as the CLI does; a test decides it.
- [ ] Given `brood-cli` and `brood-api/src/lib.rs`, then neither expands a compound or matches
  `Launched` itself.
- [ ] Given the tests of `brood-api` and `brood-cli` for tasks and launch, then they pass unchanged.

## Read first

- Touches: `crates/brood-api/src/run.rs`, `crates/brood-api/src/lib.rs`,
  `crates/brood-cli/src/main.rs`, `crates/brood-cli/src/run.rs`
- API-vscode-tasks-and-launch-run.
- Golden path: `after_start`, shared by `brood up` and the API (ARC-start-steps-in-one-place).

## Blocked by

- None (can start immediately)

## Mode

unattended:

- Decided by test: the three criteria.
- Isolated: the run of tasks; a wrong result costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red test; the first criterion, red before the move, proves it right.
- Stop: after three attempts at a criterion that stays red, the session leaves its state here and
  hands off.
