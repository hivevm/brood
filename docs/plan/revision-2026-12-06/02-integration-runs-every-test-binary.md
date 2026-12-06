# Ticket: The integration check runs every test binary, so that one failure hides no other

## What to build

`scripts/check-integration.sh` runs `cargo test --workspace --locked -- --ignored`, which stops
at the first test binary that fails. A failure in one binary hides the failures of the binaries
after it until the next round of CI. Run it with `--no-fail-fast`, so that one run names every
failing engine test. Do the same for the checklist's run.

Evidence:
- PR #29: the first round failed in `claude.rs`. The Session engine test in `exec_tunnel.rs` did
  not run until the third round, where it failed.
- PR #31: the Git URL test and the API's engine test failed in two rounds that one run could have
  shown at once.

## Acceptance criteria

- [ ] Given two failing engine test binaries, when `scripts/check-integration.sh` runs, then its
  output names the failures of both, and it fails.
- [ ] The self-test `scripts/test-check-integration.sh` expects `--no-fail-fast` in the fake
  cargo's arguments, in its fixture table.
- [ ] `scripts/check-all.sh` passes.

## Read first

- Touches: `scripts/check-integration.sh`, `scripts/test-check-integration.sh`,
  `scripts/fixtures/` (its table)
- OPS-engine-tests-in-ci-alone; NUC-checks-are-bash.
- CONVENTIONS: a check's cases are a table.

## Blocked by

- None (can start immediately)

## Mode

unattended. Its criteria are decided by the self-test. One script and its table, which one revert
undoes. It touches nothing the harness ADR keeps with the human. A wrong result shows as a red
self-test. Stop after two attempts that stay red.
