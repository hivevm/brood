# SEC-actions-pinned-checked-by-adapter: Workflows reference actions by major tag, the release workflow by commit SHA, checked by a script of the GitHub adapter

- **Status:** 🟡 proposed
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `.github/workflows/`, `.github/dependabot.yml`, `.github/scripts/check-action-refs.sh`, `.github/scripts/test-check-action-refs.sh`, the table of that check in `nuc.toml`
- **Supersedes:** [SEC-release-actions-pinned-by-sha](SEC-release-actions-pinned-by-sha.md)

## Context

Brood's workflows call actions published by others, today only those of GitHub itself. An action's
tag can be moved to other code. The moved code then runs with the rights of the workflow that calls
it. A commit SHA cannot be moved.

The release workflow
([OPS-releases-on-version-path-tags](OPS-releases-on-version-path-tags.md)) holds the rights to
write the repository's contents, publish a release, and attest provenance. A moved tag there would
run with those rights. The other workflows hold `contents: read`, hold no secret, and publish
nothing. For them a major tag keeps the actions current at one pull request per major.

SEC-release-actions-pinned-by-sha decided this and cited NUC-host-is-an-adapter §2 for where the
check stands. The template release v0.16.0 changed that clause in meaning. The adapter is now the
host's directory, its scripts under `.github/scripts/`. The template's sensor became
`nuc sense action-refs`. A check of the adapter is a `[[check]]` table
([NUC-host-is-an-adapter §3](NUC-host-is-an-adapter.md)).

The release's notes ask a project to supersede an ADR that cites such a clause
(NUC-decisions-are-proposed-then-accepted §6). So this ADR restates the decision whole, its clauses
under the same numbers. Only the place of the check and its Enforcement change.

## Decision

We will reference actions by major tag in every workflow but the release workflow, and by commit
SHA there.

1. **Major tag.** Every workflow but `.github/workflows/release.yml` must reference an action as
   `owner/name@vN`.
2. **Commit SHA.** `.github/workflows/release.yml` must reference an action by its full commit
   SHA, followed by a comment naming the release tag, as `owner/name@<sha> # vX.Y.Z`.
3. **Current.** `.github/dependabot.yml` must keep a `github-actions` entry. It raises a new major
   for a tag and a new release for a SHA.
4. **Check.** A check of the GitHub adapter must fail on a reference that breaks clause 1 or
   clause 2, the comment included. It must fail where the entry of clause 3 is missing.
   - `nuc.toml` must declare the check and its self-test as `[[check]]` tables.

**Out of scope:** a list of trusted owners of actions.

## Latitude

None.

## Alternatives considered

- **Keep SEC-release-actions-pinned-by-sha as it reads** — no new record. It names the check under
  `scripts/host/github/`, which v0.16.0 no longer reads. It cites a clause that changed in meaning.
- **Major tags everywhere** — as the template ships them. In the release workflow a moved tag would
  run in the part that holds the rights to publish.
- **Commit SHAs everywhere** — every workflow's update becomes a pull request per release of each
  action. Those workflows hold no rights worth guarding.
- **Name the check and its sensor by their paths in the Decision** — each move of a script would
  supersede the ADR once more. The Decision names the adapter, and the Enforcement the paths.

## Sources / Prior art

- GitHub, *Security hardening for GitHub Actions*, using third-party actions —
  <https://docs.github.com/en/actions/security-for-github-actions/security-guides/security-hardening-for-github-actions#using-third-party-actions>.
- Dependabot, updates of actions pinned by SHA —
  <https://docs.github.com/en/code-security/dependabot/working-with-dependabot/keeping-your-actions-up-to-date-with-dependabot>.
- The template's release notes of v0.16.0 —
  <https://github.com/hivevm/nuc/releases/tag/v0.16.0>.

## Consequences

- Positive: the actions of the part that publishes are the code their SHAs name. That part runs
  no build, so no code of the dependencies runs with its rights
  ([OPS-releases-on-version-path-tags §7](OPS-releases-on-version-path-tags.md)).
- Negative / trade-offs: two forms side by side, which the check keeps apart by file.
- Negative / trade-offs: the check needs `nuc` on the PATH, since it calls the template's sensor.
- Follow-ups: none.

## Enforcement

`.github/scripts/check-action-refs.sh` fails as clause 4 says. It runs `nuc sense action-refs`
once per form, each on a temporary repository. It exits 2 where `nuc` cannot read one. `nuc gate`
runs it by its table, locally and in CI. `.github/scripts/test-check-action-refs.sh` tests it. The
check's self-test cites this ADR with a `Verifies:` marker from its acceptance on.
