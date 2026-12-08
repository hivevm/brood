# Ticket: Self-tests that commit run without the developer's git identity

## What to build

`scripts/test-build-release.sh` failed 4 of 25 cases in CI with "Committer identity unknown"
(fixed in e7be3a9). The Dev Container has a git identity; the runner has none, so the slip showed
only in CI.

Every self-test under `scripts/` that commits runs its git under `GIT_CONFIG_GLOBAL=/dev/null`
and `GIT_CONFIG_NOSYSTEM=1`, and sets the identity it needs itself, so the Dev Container fails as
CI does.

## Acceptance criteria

- [ ] Given a self-test that commits without setting an identity, when it runs in the Dev Container,
  then it fails as in CI.
- [ ] Given the self-tests as they are, then `scripts/check-all.sh` passes.

## Read first

- Touches: `scripts/test-*.sh`, `scripts/lib/`
- The convention *A self-test asserts what it builds*.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- Decided by test: the two criteria, the first made to fail once by removing an identity.
- Isolated: the self-tests; a wrong result costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red check; the first criterion proves it right.
- Stop: after three attempts at a criterion that stays red, the session leaves its state here and
  hands off.
