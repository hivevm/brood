# SEC-release-actions-pinned-by-sha: Workflows reference actions by major tag, the release workflow by commit SHA, checked in the GitHub adapter

- **Status:** 🟢 accepted
- **Date:** 2026-12-16
- **Deciders:** Brood maintainers
- **Applies to:** `.github/workflows/`, `.github/dependabot.yml`, the check of action references under `scripts/host/github/`
- **Supersedes:** [SEC-action-refs-sha-for-release](SEC-action-refs-sha-for-release.md)

## Context

Brood's workflows call actions published by others, today only those of GitHub itself. An action's
tag can be moved to other code, and the moved code then runs
with the rights of the workflow that calls it. A commit SHA cannot be moved.

The release workflow
([OPS-releases-on-version-path-tags](OPS-releases-on-version-path-tags.md)) holds the rights to
write the repository's contents, publish a release, and attest provenance. A moved tag there
would run with those rights. The other workflows hold `contents: read`, hold no secret, and
publish nothing. For them a major tag keeps the actions current at one pull request per major,
and a moved tag reaches nothing worth guarding.

[SEC-action-refs-sha-for-release](SEC-action-refs-sha-for-release.md) decided these forms. Its
clause 4 names the check and its sensor by their paths under `scripts/`. Both read `.github/`, so
the template's release v0.13.3 allows them only in the GitHub adapter
([NUC-host-is-an-adapter §2](NUC-host-is-an-adapter.md)). This ADR keeps clauses 1 to 3 and
restates clause 4.

## Decision

We will reference actions by major tag in every workflow but the release workflow, and by commit
SHA there.

1. **Major tag.** Every workflow but `.github/workflows/release.yml` must reference an action as
   `owner/name@vN`.
2. **Commit SHA.** `.github/workflows/release.yml` must reference an action by its full commit
   SHA, followed by a comment naming the release tag, as `owner/name@<sha> # vX.Y.Z`.
3. **Current.** `.github/dependabot.yml` must keep a `github-actions` entry, which raises a new
   major for a tag and a new release for a SHA.
4. **Check.** A check of the GitHub adapter must fail on a reference that breaks clause 1 or
   clause 2, the comment included. It must fail where the entry of clause 3 is missing.

**Out of scope:** a list of trusted owners of actions.

## Latitude

None.

## Alternatives considered

- **Major tags everywhere** — an earlier decision kept every action at its major tag, as the
  template ships them, with Dependabot raising the next major. It held while CI held no secret
  and published nothing, and it named a release workflow as the case that calls for the decision
  again. In the release workflow a moved tag would run in the part that holds the rights to
  publish.
- **Commit SHAs everywhere** — every workflow's update becomes a pull request per release of each
  action, for workflows that hold no rights worth guarding.
- **Name the paths in the decision again** — exact, and the next move of a script supersedes the
  ADR once more.
- **Keep the old ADR and its old paths** — its clause 4 asks for two files that no longer exist.

## Sources / Prior art

- GitHub, *Security hardening for GitHub Actions*, using third-party actions —
  <https://docs.github.com/en/actions/security-for-github-actions/security-guides/security-hardening-for-github-actions#using-third-party-actions>.
- Dependabot, updates of actions pinned by SHA —
  <https://docs.github.com/en/code-security/dependabot/working-with-dependabot/keeping-your-actions-up-to-date-with-dependabot>.

## Consequences

- Positive: the actions of the part that publishes are the code their SHAs name. That part runs
  no build, so no code of the dependencies runs with its rights
  ([OPS-releases-on-version-path-tags §7](OPS-releases-on-version-path-tags.md)).
- Negative / trade-offs: two forms side by side, which the check keeps apart by file.
- Follow-ups: none.

## Enforcement

`scripts/host/github/check-action-refs.sh` fails as clause 4 says. It runs
`scripts/host/github/sensor-action-refs.sh` once per form. `scripts/check-all.sh` finds the check in
the adapter and runs it, locally and in CI. `scripts/host/github/test-check-action-refs.sh` tests
it. The check and its test cite this ADR with a `Verifies:` marker from its acceptance on.
