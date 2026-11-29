# Ticket: Find and fix the cause of the image pull that failed in CI

## What to build

The CI runs of pull requests #18 and #20 failed once each on the pull of an image, and passed on
the next run. A flaky test is a defect
([`AGENTS.md` §5](../../../AGENTS.md#5-quality-bar--definition-of-done)),
so the cause is found and fixed, in Brood or in the workflow, never by running the job again.

## Acceptance criteria

- [ ] Given the logs of the failed runs, when they are read, then the hand-off names the job, the
  image, the registry, and the error.
- [ ] Given a cause in Brood, such as `DockerBackend::pull` failing on a transient error of the
  registry, when it is fixed, then a test on the fake Backend or a unit test decides the fix.
- [ ] Given a cause in the workflow, when it is fixed, then the change names it in its hand-off.

## Read first

- Touches: `crates/brood-core/src/docker.rs`, `.github/workflows/checks.yml`
- ARC-backends-start-containers; the header of `checks.yml`.

## Blocked by

- None (can start immediately)

## Mode

with the human: the logs are read through `gh`, which runs on the human's instruction
(NUC-main-only-via-pr §2), and the cause is not yet known.
