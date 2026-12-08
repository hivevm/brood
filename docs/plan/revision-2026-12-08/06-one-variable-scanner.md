# Ticket: One scanner reads `${...}`

## What to build

The scan of `${...}` is written five times: `substitute_in` and `container_substitute` of
`crates/brood-devcontainer/src/vars.rs`, and `substitute`, `inputs_in`, and `unknown_variables`
of `vscode.rs`. `vscode.rs` keeps its list of known variables twice, and the two lists must
agree. An unclosed `${` is kept by one and refused by the other. 20a29dd added
`unknown_variables` for the #48 finding "an unknown variable refused after a dependency ran".
`run.rs` of `brood-api` finds inputs by scanning a `Debug` print of a launch configuration.

One scanner yields the variables of a string with their spans; each place maps over it. The
known variables of `vscode` are listed once.

## Acceptance criteria

- [ ] Given an unclosed `${`, when either reader meets it, then each treats it as its ADR decides,
  and a test names that behaviour.
- [ ] Given a variable added to the known list, then it is added in one place.
- [ ] Given `brood-api`, then it finds inputs without formatting a configuration with `{:?}`.

## Read first

- Touches: `crates/brood-devcontainer/src/vars.rs`, `crates/brood-devcontainer/src/vscode.rs`,
  `crates/brood-api/src/run.rs`
- API-subset-grown-by-accepted-adrs §4, API-vscode-tasks-and-launch-run.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- Decided by test: the three criteria.
- Isolated: the reading of variables, no engine; a wrong result costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red test; the tests of `vars` and `vscode` prove it right.
- Stop: after three attempts at a criterion that stays red, the session leaves its state here and
  hands off.
