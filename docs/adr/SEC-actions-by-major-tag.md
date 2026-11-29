# SEC-actions-by-major-tag: Workflows keep referencing actions by major version tag

- **Status:** ⚪ superseded by [SEC-action-refs-sha-for-release](SEC-action-refs-sha-for-release.md)
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** `.github/workflows/`, `.github/dependabot.yml`

## Context

The template's workflows reference first-party actions by major version tag, with Dependabot
raising the next major. Brood's CI holds no secret and publishes nothing yet, and the first
toolchain action, `dtolnay/rust-toolchain`, is the only third-party one the build adds.

## Decision

We will keep referencing actions by major version tag, as the template ships them, with Dependabot
raising the next major.

**Out of scope:** a release workflow that publishes binaries, which calls for this decision again.

## Alternatives considered

None — cheap to reverse.

## Sources / Prior art

None — cheap to reverse.

## Consequences

None — cheap to reverse.

## Enforcement

`scripts/check-all.sh` and the job `sensors` run `scripts/sensor-action-refs.sh --require
major-tag`, beside a comment that cites this ADR with a `Verifies:` marker.
