# Ticket: Propose one ADR for which CI jobs decide the engine tests

## What to build

OPS-engine-tests-only-in-ci says in its title, in OPS-engine-tests-only-in-ci §4, and in
OPS-engine-tests-only-in-ci §6 that the CI check `integration` alone decides the engine tests.
ARC-host-ids-gated-per-engine §8 adds the required jobs `podman` and `kiri`, which run the same
check on other engines (`.github/workflows/checks.yml`), and `CONTRIBUTING.md` names all three as
required. Two accepted ADRs name different gates.

A superseding ADR of OPS-engine-tests-only-in-ci, proposed through `propose-adr`, names the jobs
that decide the engine tests, each with its engine.

## Acceptance criteria

- [ ] Given the proposal, when the human decides it, then it is accepted or rejected, and on
  acceptance the old ADR flips and its markers move by a map.
- [ ] Given the accepted ADR, then the jobs it names are the required engine jobs of `checks.yml`.

## Read first

- Touches: `docs/adr/`, `.github/workflows/checks.yml`, `CONTRIBUTING.md`
- OPS-engine-tests-only-in-ci, ARC-host-ids-gated-per-engine.

## Blocked by

- None (can start immediately)

## Mode

with the human: an ADR is the human's to accept, and `docs/adr/` is kept with the maintainer.
