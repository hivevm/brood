# OPS-releases-on-version-path-tags: A release is cut by pushing a tag version/X.Y.Z on main, which a workflow builds into a static Linux archive with checksums and provenance

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `.github/workflows/release.yml`, `scripts/build-release.sh`, the tags `version/*` and the GitHub Releases of this repository
- **Supersedes:** [OPS-releases-on-version-tags](OPS-releases-on-version-tags.md)

## Context

[OPS-releases-on-version-tags](OPS-releases-on-version-tags.md) cuts a release when a maintainer
pushes a tag `vX.Y.Z` on `main`. The template this repository is derived from names its own
releases `vX.Y.Z` too ([NUC-releases-are-semver-tags §1](NUC-releases-are-semver-tags.md)). That
ADR applies to the tags of the template's repository, not to Brood's.

On 2026-12-07 the maintainer chose the form `version/X.Y.Z` for Brood's release tags, always set
on `main`, with the release workflow running on it. The first push of `v0.3.0` did not run: the
environment `release` still allowed the branch `main` alone. Everything else of the superseded
decision holds: the checks, the build, the archive, the provenance, the rights, and the
environment.

## Decision

We will cut each release by pushing a tag `version/X.Y.Z` on `main`; a workflow then publishes a
static x86_64 Linux archive with checksums and provenance.

1. **Trigger.** The workflow `.github/workflows/release.yml` runs on the push of a tag
   `version/X.Y.Z`. A dispatch on that tag runs it again where a run failed before it published.
   Either way the tag's own workflow file runs, and no run on a branch builds or publishes. The
   version is the tag's, without its `version/`.
2. **Checks.** Before it builds, the workflow must refuse a tag whose version differs from the
   workspace's in `Cargo.toml` at the tagged commit. It must refuse a tag whose commit does not
   lie on `main`. Publishing fails where the tag's GitHub Release exists already.
3. **Build.** `scripts/build-release.sh` must build `brood` for `x86_64-unknown-linux-musl` and
   the Brood Server for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`, with
   `--locked`, after the checks of `scripts/check-build.sh`.
4. **Archive.** The release holds one archive, `brood-X.Y.Z-x86_64-unknown-linux-musl.tar.gz`. Its
   one folder `brood-X.Y.Z/` holds `brood`, `brood-server/<target>/brood-server` for both targets,
   the licences, and `README.md`.
5. **Checksums.** The release holds `SHA256SUMS`, the SHA-256 of the archive in the form
   `sha256sum -c` reads.
6. **Provenance and publish.** The workflow must attest the archive's build provenance with
   GitHub's artifact attestations, so that `gh attestation verify` checks it. It creates the
   GitHub Release of the tag through `gh`, with the archive and `SHA256SUMS`, and makes no tag.
   An annotated tag's message, as written and without a signature, is the release's notes; a
   lightweight tag gets the notes GitHub generates.
7. **Rights.** The workflow builds in a part of its own that holds `contents: read` alone and hands
   the archive on as an artifact. A second part attests and publishes it and holds `contents:
   write`, `id-token: write`, and `attestations: write`; it runs no build and no code of the
   dependencies. Every other workflow keeps `contents: read`. The tag reaches a script through the
   environment alone, never by an expression in its text.
8. **Environment.** The publishing part runs in the environment `release`. Its deployment rules, a
   repository setting, allow the tags `version/*` alone. A ruleset of the repository must let only
   the maintainers create, move, or delete a tag `version/*`. A tag runs the workflow file of its
   own commit. Without the ruleset, whoever pushes a branch tags a workflow file of their own and
   publishes.

**Out of scope:**

- builds for aarch64 hosts, macOS, and Windows;
- installers, packages, and signatures beyond the attestation;
- how the version in `Cargo.toml` moves, which a pull request does before a release;
- the tag `v0.3.0` pushed before this decision, which the maintainer deletes or keeps.

## Latitude

None.

## Alternatives considered

- **Tags `vX.Y.Z`** — the superseded form. It is the template's form for the template's own
  releases.
- **A dispatch given the version** — the decision before the superseded one. The version is typed
  a third time, after `Cargo.toml` and the notes.
- **A tag push without a dispatch to run again** — a failed run would be repeated only by a re-run
  in GitHub's page, or by deleting and pushing the tag again.
- **A release on every merge that moves the version** — no human step at all, where the maintainer
  cuts each release.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- GitHub, *Events that trigger workflows*, `push` with `tags` filters, where `/` in a pattern
  matches the `/` of a tag —
  <https://docs.github.com/en/actions/writing-workflows/choosing-when-your-workflow-runs/events-that-trigger-workflows#push>.
- GitHub, *Deployment environments*, deployment branches and tags —
  <https://docs.github.com/en/actions/managing-workflow-runs-and-deployments/managing-deployments/managing-environments-for-deployment>.
- GitHub, *Using artifact attestations to establish provenance for builds* —
  <https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations/using-artifact-attestations-to-establish-provenance-for-builds>.

## Consequences

- Positive: a release is `git tag -a version/X.Y.Z` and `git push origin version/X.Y.Z`; the tag's
  message becomes the notes.
- Positive: Brood's release tags are apart from the template's `vX.Y.Z`.
- Positive: a user checks the archive with `sha256sum -c`, and with `gh attestation verify`
  against the source ref `refs/tags/version/X.Y.Z`.
- Negative / trade-offs: the checks of clause 2 live in the workflow file the tag runs, so they
  stop a mistake, not a pusher who changed that file. The ruleset of clause 8 is what stops that.
- Negative / trade-offs: the environment's deployment rules and the ruleset are repository
  settings, which no check reads; the maintainer sets them for `version/*`.
- Negative / trade-offs: GitHub starts no workflow for a push of more than three tags at once,
  so a release tag is pushed alone.
- Negative / trade-offs: the release workflow holds write rights, which the reference to its
  actions has to answer for
  ([SEC-action-refs-sha-for-release](SEC-action-refs-sha-for-release.md)).

## Enforcement

`scripts/test-build-release.sh` runs `scripts/build-release.sh` against a fake `cargo`. It checks
each refusal of `--check-tag`. They are a version not of the form, one not the workspace's, no
tag `version/X.Y.Z`, a tag on another commit, no `main` fetched, and a commit off `main`. It checks
the archive's layout, its modes, its checksum line, and that two packings of one build are the
same. It cites this ADR with a `Verifies:` marker.

**Not mechanically decidable:** clauses 1 and 6 to 8. The workflow's triggers, its attestation,
its rights, and its environment are read by no check. The review of each change to `release.yml`
checks them. The environment's deployment rules and the ruleset are repository settings.
