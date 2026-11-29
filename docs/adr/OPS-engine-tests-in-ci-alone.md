# OPS-engine-tests-in-ci-alone: No one runs the engine tests before a push; the job integration decides them, at the cost of a round of CI

- **Status:** 🟡 proposed
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `scripts/check-integration.sh`, `.github/workflows/checks.yml`, every change that reaches the container engine

## Context

The tests that need a container engine run through `scripts/check-integration.sh`, which
`scripts/check-all.sh` calls. Where `docker info` answers, they run; where it does not, the check
says it skipped. The job `integration` passes `--require-engine`, so there they must run. The Dev
Container has no engine
([OPS-devcontainer-rust-without-engine §3](OPS-devcontainer-rust-without-engine.md)), and its
clause 4 runs those tests in the job `integration`. The agents work in the Dev Container.

In the spec nuc-definitions, three faults showed only in CI, and each cost a round of CI: a
name taken for a container by `brood forward <name>`, and two faults of one new test, which ran
in the user's home and compared a line the terminal ended with CR LF. A design revision asked
whether someone must run the engine tests before a push.

## Decision

We will run the engine tests before a push only where an engine answers, and leave them to the
job `integration` everywhere else.

1. **No duty before a push.** Neither an agent nor the maintainer must run the engine tests on a
   host with an engine before a push. `scripts/check-all.sh` runs them wherever an engine answers,
   as it does now.
2. **The job decides.** A change that reaches the engine is ready for `main` only once the job
   `integration` passed on its pull request. A fault the job finds is fixed on the branch, never
   run again until green.
3. **What lowers the cost.** A fault of a kind the job found once becomes a test without an
   engine, a check, or a convention, where one can decide it. A design revision counts the rounds
   of CI the faults cost.

**Out of scope:** an engine reachable from the Dev Container, which
[OPS-devcontainer-rust-without-engine](OPS-devcontainer-rust-without-engine.md) leaves to a
superseding ADR.

## Latitude

None.

## Alternatives considered

- **A duty to run `scripts/check-all.sh` on a host with an engine before a push** — each change
  to the engine would wait for the maintainer's host, though the job runs the same tests on every
  pull request.
- **An engine inside the Dev Container, such as nested Podman without privileges** — it weighs
  against Q-1 and needs a host that proves it, as
  [OPS-devcontainer-rust-without-engine](OPS-devcontainer-rust-without-engine.md) says.

## Sources / Prior art

- The hand-offs of the spec nuc-definitions and its design revision, which counted the rounds.

## Consequences

- Positive: an agent in the Dev Container works without a host engine, and no push waits on one.
- Negative / trade-offs: a fault that only an engine shows costs a round of CI, some minutes of
  the job `integration` and a force push of the fix.
- Follow-ups: tests without an engine for the kinds of fault the job keeps finding.

## Enforcement

The job `integration` of `checks.yml` runs `scripts/check-integration.sh --require-engine`. A
pull request whose engine tests fail is red. **Not mechanically decidable:** that a fault the job
found once becomes a test, a check, or a convention. A design revision reads it from the rounds of
CI.
