# OPS-releases-by-manual-workflow: A release is cut by hand in a workflow, as a static Linux archive with checksums and provenance

- **Status:** ⚪ superseded by [OPS-releases-on-version-tags](OPS-releases-on-version-tags.md)
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `.github/workflows/release.yml`, `scripts/build-release.sh`, the tags `v*` and the GitHub Releases of this repository

## Context

Brood has been built from source alone. The maintainer wants a release that a user downloads and
runs, cut only by hand, and for now only for Linux. `brood` looks for the Brood Server binaries in
a folder `brood-server/` beside it
([OPS-server-binaries-beside-brood](OPS-server-binaries-beside-brood.md)), and a container may run
on x86_64 or aarch64, so a release carries both. The Brood Server already links static for musl
with the toolchain's own linker ([OPS-server-linked-static-musl](OPS-server-linked-static-musl.md)),
and `brood` has no C dependency, so it links the same way and runs on every Linux distribution.

A release publishes code that runs on users' hosts with the power of their container engine. A
user should be able to check what they downloaded and where it was built.

## Decision

We will cut each release by hand in a workflow that publishes a static x86_64 Linux archive of
`brood` and its servers, with checksums and provenance.

1. **By hand.** The workflow `.github/workflows/release.yml` runs only on `workflow_dispatch`, on
   `main`, given a version `X.Y.Z`. It must refuse a version other than the workspace's version in
   `Cargo.toml`, and a tag `vX.Y.Z` that exists already.
2. **Build.** `scripts/build-release.sh` must build `brood` for `x86_64-unknown-linux-musl` and
   the Brood Server for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`, with
   `--locked`, after the checks of `scripts/check-build.sh`.
3. **Archive.** The release holds one archive, `brood-X.Y.Z-x86_64-unknown-linux-musl.tar.gz`. Its
   one folder `brood-X.Y.Z/` holds `brood`, `brood-server/<target>/brood-server` for both targets,
   the licences, and `README.md`.
4. **Checksums.** The release holds `SHA256SUMS`, the SHA-256 of the archive in the form
   `sha256sum -c` reads.
5. **Provenance.** The workflow must attest the archive's build provenance with GitHub's artifact
   attestations, so that `gh attestation verify` checks it.
6. **Publish.** The workflow creates the tag `vX.Y.Z` on the commit it built and the GitHub
   Release of that tag with the archive and `SHA256SUMS`, through `gh`.
7. **Rights.** The workflow builds in a job that holds `contents: read` alone and hands the
   archive on as an artifact. A second job attests and publishes it and holds `contents: write`,
   `id-token: write`, and `attestations: write`; it runs no build and no code of the
   dependencies. Every other workflow keeps `contents: read`.
8. **Environment.** The publishing job runs in the environment `release`, whose deployment
   branches the repository settings limit to `main`. A run dispatched from another branch cannot
   publish, whatever its workflow file says.

**Out of scope:**

- builds for aarch64 hosts, macOS, and Windows;
- installers, packages, and signatures beyond the attestation;
- release notes beyond the ones GitHub generates;
- how the version in `Cargo.toml` moves, which a pull request does before a release.

## Latitude

None.

## Alternatives considered

- **A release on every tag pushed** — a tag pushed by mistake would publish, and the maintainer
  wants each release cut by hand.
- **A dynamic glibc build** — it runs only on distributions with the runner's glibc or a newer one.
- **Only a workflow artifact, no release** — it expires, and has no address a user finds.
- **Checksums alone** — they show that a download is whole, not where it was built.
- **A release action such as `softprops/action-gh-release`** — one third-party action more with
  write rights, where `gh` on the runner does the same.

## Sources / Prior art

- GitHub, *Using artifact attestations to establish provenance for builds* —
  <https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations/using-artifact-attestations-to-establish-provenance-for-builds>.
- GitHub CLI, `gh release create` — <https://cli.github.com/manual/gh_release_create>.
- SLSA, *Build provenance* — <https://slsa.dev/spec/v1.0/provenance>.

## Consequences

- Positive: a user downloads one archive that runs on any x86_64 Linux, and checks it with
  `sha256sum -c` and `gh attestation verify`.
- Negative / trade-offs: the release workflow holds write rights, which the reference to its
  actions has to answer for
  ([SEC-action-refs-sha-for-release](SEC-action-refs-sha-for-release.md)).
- Negative / trade-offs: the version in `Cargo.toml` must move in a pull request before each
  release.
- Follow-ups: builds for aarch64 hosts and macOS.

## Enforcement

`scripts/test-build-release.sh` runs `scripts/build-release.sh` against a fake `cargo` and checks
the archive's layout, its modes, its checksum line, and that two packings of one build are the
same. The workflow's refusal of a wrong version or an existing tag lives in
`scripts/build-release.sh --check-version`, which the self-test covers. Both cite this ADR with a
`Verifies:` marker.

**Not mechanically decidable:** clauses 1 and 5 to 8. The workflow runs only on dispatch,
attests, publishes, splits its rights, and runs in its environment. No check reads a
workflow's jobs. The review of each change to `release.yml` checks them, and the deployment
branches of the environment are a repository setting.
