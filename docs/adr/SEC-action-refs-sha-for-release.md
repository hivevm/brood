# SEC-action-refs-sha-for-release: Workflows reference actions by major tag, the release workflow by commit SHA

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `.github/workflows/`, `.github/dependabot.yml`, `scripts/check-action-refs.sh`
- **Supersedes:** [SEC-actions-by-major-tag](SEC-actions-by-major-tag.md)

## Context

SEC-actions-by-major-tag keeps every action at its major version tag, with Dependabot raising the
next major. It left out a release workflow that publishes binaries, which calls for the decision
again. Such a workflow now exists
([OPS-releases-by-manual-workflow](OPS-releases-by-manual-workflow.md)). It holds the rights to
push a tag, publish a release, and attest provenance. A tag of an action can be moved to other
code, and in that workflow the moved code would run with those rights. A commit SHA cannot be
moved.

The other workflows hold `contents: read` and publish nothing, so the reasons of the superseded
ADR stand for them.

## Decision

We will reference actions by major tag in every workflow but the release workflow, and by commit
SHA there.

1. **Major tag.** Every workflow but `.github/workflows/release.yml` must reference an action as
   `owner/name@vN`.
2. **Commit SHA.** `.github/workflows/release.yml` must reference an action by its full commit
   SHA, followed by a comment naming the release tag, as `owner/name@<sha> # vX.Y.Z`.
3. **Current.** `.github/dependabot.yml` must keep a `github-actions` entry, which raises a new
   major for a tag and a new release for a SHA.
4. **Check.** `scripts/check-action-refs.sh` must run `scripts/sensor-action-refs.sh` with
   `--require major-tag` on every workflow but the release workflow, and with `--require sha` on
   the release workflow. It must refuse a SHA in the release workflow without the comment of
   clause 2.

**Out of scope:** a list of trusted owners of actions.

## Latitude

None.

## Alternatives considered

- **Major tags everywhere**, as before — a moved tag would run in the job that holds the rights
  to publish.
- **Commit SHAs everywhere** — every workflow's update becomes a pull request per release of each
  action, for workflows that hold no rights worth guarding.

## Sources / Prior art

- GitHub, *Security hardening for GitHub Actions*, using third-party actions —
  <https://docs.github.com/en/actions/security-for-github-actions/security-guides/security-hardening-for-github-actions#using-third-party-actions>.
- Dependabot, updates of actions pinned by SHA —
  <https://docs.github.com/en/code-security/dependabot/working-with-dependabot/keeping-your-actions-up-to-date-with-dependabot>.

## Consequences

- Positive: the actions of the job that publishes are the code their SHAs name. The job runs no
  build, so no code of the dependencies runs with its rights
  ([OPS-releases-by-manual-workflow §7](OPS-releases-by-manual-workflow.md)).
- Negative / trade-offs: two forms side by side, which the check keeps apart by file.
- Follow-ups: none.

## Enforcement

`scripts/check-all.sh` and the job `sensors` run `scripts/check-action-refs.sh`, and
`scripts/test-check-action-refs.sh` tests it. Both cite this ADR with a `Verifies:` marker.
