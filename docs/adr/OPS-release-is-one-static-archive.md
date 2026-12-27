# OPS-release-is-one-static-archive: A release is one static archive of `brood` with both Brood Servers embedded

- **Status:** 🟢 accepted
- **Date:** 2026-12-21
- **Deciders:** Brood maintainers
- **Applies to:** `.github/workflows/release.yml`, `scripts/build-release.sh`, `scripts/build-server.sh`, `.cargo/config.toml`, `crates/brood-server/`, `crates/brood-core/`, `crates/brood-cli/`, the tags `version/*` and the GitHub Releases of this repository

## Context

The Brood Server runs in any Linux container on x86_64 or aarch64, with no runtime dependency in
it (Q-4, Q-5). The Brood Server and its dependencies are pure Rust. The musl targets ship their own
C runtime objects, and the `rust-lld` linker of the toolchain links them, with no C compiler
involved. `brood` has no C dependency, so it links the same way and runs on every Linux
distribution.

`brood` places a Brood Server that matches its own version, for the container's architecture
([SEC-servers-placed-and-pruned](SEC-servers-placed-and-pruned.md)). It uploads the binary's bytes
through the Backend. So `brood` carries two binaries built for other targets than its own. Cargo
cannot build a dependency for another target on stable Rust: its artifact dependencies are
unstable, and the toolchain is pinned to stable
([OPS-rust-workspace-checked-by-nuc §1](OPS-rust-workspace-checked-by-nuc.md)).

On 2026-12-21 the maintainer asked whether `brood` could download the Brood Server instead, into
its cache folder. Weighed against that, the maintainer chose to embed it. Forces:

- **The release script orders the builds.** `scripts/build-release.sh` builds both servers before
  `brood`. A build script of `brood-core` can embed files that exist when it runs, named by a
  variable. Cargo's ordering is not needed for that.
- **A developer builds often.** Embedding needs the servers built first, which a plain
  `cargo build` does not do. A developer and a test point `brood` at a build directory.
- **The size stays.** The two servers are about 3 MB each. The archive held them beside `brood`
  before, and `brood` holds them now.

Brood ships as a download a user runs. A release publishes code that runs on users' hosts with the
power of their container engine. A user checks what was downloaded and where it was built.

The maintainer cuts each release by hand, and the tag is the release's one name. The template
this repository derives from names its own releases `vX.Y.Z`
([NUC-releases-are-semver-tags §1](NUC-releases-are-semver-tags.md)). That ADR applies to the tags
of the template's repository, not to Brood's. Brood's release tags take the form `version/X.Y.Z`,
always on `main`, so that they stand apart from the template's.

A tag runs the workflow file of its own commit. Whoever creates a tag therefore chooses the
workflow that publishes. GitHub's environments and rulesets limit who that is.

## Decision

We will link the Brood Server static for both musl targets with `rust-lld`, and cut each release by
pushing a tag `version/X.Y.Z` on `main`, from which a workflow publishes a static x86_64 Linux
archive of one `brood` with both servers embedded, with checksums and provenance.

1. **Linker.** `.cargo/config.toml` must set `rust-lld` as the linker of both musl targets.
2. **Pure Rust.** `brood-server` must not depend on a crate that compiles C code.
3. **Script.** `scripts/build-server.sh` must build the release binary of `brood-server` for both
   targets.
4. **Static.** Each binary must run in an image that holds nothing but the binary.
5. **Embedding.** Where the variable `BROOD_EMBED_SERVER_DIR` is set at the build of `brood-core`,
   its build script must embed `$BROOD_EMBED_SERVER_DIR/<target>/brood-server` for both targets.
   - The build must fail where either binary is missing, and name the path.
   - Cargo must build `brood-core` again when either binary or the variable changes.
   - The build must refuse a relative path, and name the variable.
   - Without the variable, the build embeds nothing.
6. **Lookup.** `brood-core` must take the binary for a container's target from the first of these
   that holds it:
   1. `$BROOD_SERVER_DIR/<target>/brood-server`, where the variable is set at run time;
   2. the binary embedded;
   3. `<directory of the brood binary>/brood-server/<target>/brood-server`.
7. **Missing binary.** Where none holds the binary, `brood` must fail with a message. The message
   names the path it tried and says that no server is embedded.
8. **Trigger.** The workflow `.github/workflows/release.yml` runs on the push of a tag
   `version/X.Y.Z`. A dispatch on that tag runs it again where a run failed before it published.
   Either way the tag's own workflow file runs, and no run on a branch builds or publishes. The
   version is the tag's, without its `version/`.
9. **Checks.** Before it builds, the workflow must refuse a tag whose version differs from the
   workspace's in `Cargo.toml` at the tagged commit. It must refuse a tag whose commit does not
   lie on `main`. Publishing fails where the tag's GitHub Release exists already.
10. **The release build.** `scripts/build-release.sh` must build the Brood Server for
    `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl` first. It must then build `brood`
    for `x86_64-unknown-linux-musl` with `BROOD_EMBED_SERVER_DIR` naming them, so that both
    servers are embedded (clause 5). Both builds use `--locked`, after the checks of
    `scripts/check-build.sh`.
11. **Archive.** The release holds one archive, `brood-X.Y.Z-x86_64-unknown-linux-musl.tar.gz`.
    Its one folder `brood-X.Y.Z/` holds `brood`, the licences, and `README.md`, and no folder
    `brood-server/`.
12. **Checksums.** The release holds `SHA256SUMS`, the SHA-256 of the archive in the form
    `sha256sum -c` reads.
13. **Provenance and publish.** The workflow must attest the archive's build provenance with
    GitHub's artifact attestations, so that `gh attestation verify` checks it. It creates the
    GitHub Release of the tag through `gh`, with the archive and `SHA256SUMS`, and makes no tag.
    An annotated tag's message, as written and without a signature, is the release's notes. A
    lightweight tag gets the notes GitHub generates.
14. **Rights.** The workflow builds in a part of its own that holds `contents: read` alone and
    hands the archive on as an artifact. A second part attests and publishes it and holds
    `contents: write`, `id-token: write`, and `attestations: write`. It runs no build and no code
    of the dependencies. Every other workflow keeps `contents: read`. The tag reaches a script
    through the environment alone, never by an expression in its text.
15. **Environment.** The publishing part runs in the environment `release`. Its deployment rules, a
    repository setting, allow the tags `version/*` alone. A ruleset of the repository must let
    only the maintainers create, move, or delete a tag `version/*`. A tag runs the workflow file of
    its own commit. Without the ruleset, whoever pushes a branch tags a workflow file of their own
    and publishes.

**Out of scope:**

- builds for aarch64 hosts, macOS, and Windows;
- other architectures of the Brood Server;
- installers, packages, and signatures beyond the attestation;
- signing the binaries;
- a download of the Brood Server at run time;
- how the other crates are linked: they build for the host;
- how the version in `Cargo.toml` moves, which a pull request does before a release;
- the tag `v0.3.0`, pushed under the earlier form, which the maintainer deletes or keeps.

## Latitude

None.

## Alternatives considered

- **`brood` finds the servers beside itself** — an earlier decision, with clauses 1 to 4 as here:
  `brood-core` looked for each binary under `$BROOD_SERVER_DIR` where it was set, and otherwise at
  `<directory of the brood binary>/brood-server/<target>/brood-server`, and left embedding to a
  later decision. It did not stand: `brood` alone, copied or installed by a package, could place no
  server.
- **The servers beside `brood` in the archive** — an earlier decision, with every other clause of
  the release as here: the archive's folder held `brood-server/<target>/brood-server` for both
  targets. Once `brood` embeds them, they would be shipped twice.
- **A download from the GitHub Release into the cache folder** — a single file too. It needs network
  access at the first start of each version, and a trust anchor: a binary that runs as root in the
  container would have to match a digest built into `brood`. It needs a release for every version
  a developer builds, and it fails offline.
- **Beside `brood`, with a download where it is missing** — it helps a `cargo install` alone, and
  brings every cost of the download.
- **Embedding in every build** — each `cargo build` of a developer would build the servers for two
  targets first, which a build script cannot order on stable.
- **Cargo artifact dependencies** — unstable.
- **`cross`, `cargo-zigbuild`, or a GNU C cross toolchain** — a container engine in the build,
  which the Dev Container does not have
  ([OPS-engine-checks-gate-each-engine §3](OPS-engine-checks-gate-each-engine.md)), a second
  toolchain to pin, or a package per architecture, for C code the server has none of.
- **A dispatch of the workflow given the version, on `main`** — an earlier decision. The workflow
  made the tag `vX.Y.Z` itself, and the environment allowed the branch `main` alone. The version
  was typed a third time, after `Cargo.toml` and the notes, and the tag, the one name of a
  release, was made by the workflow rather than by the maintainer.
- **A dispatch without input, the version read from `Cargo.toml`** — nothing to type, but the
  workflow would still make the tag.
- **Tags `vX.Y.Z`** — an earlier decision, with every other clause as here. It is the template's
  form for the template's own releases, so Brood's tags would not stand apart from it.
- **A tag push without a dispatch to run again** — a failed run would be repeated only by a re-run
  in GitHub's page, or by deleting and pushing the tag again.
- **A release on every merge that moves the version** — no human step at all, where the maintainer
  cuts each release.
- **Notes always generated by GitHub** — the annotated tag's message, which the maintainer writes,
  would go unused.
- **A dynamic glibc build** — it runs only on distributions with the runner's glibc or a newer one.
- **Only a workflow artifact, no release** — it expires, and has no address a user finds.
- **Checksums alone** — they show that a download is whole, not where it was built.
- **A release action such as `softprops/action-gh-release`** — one third-party action more with
  write rights, where `gh` on the runner does the same.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- The rustc book, *Platform support: `*-linux-musl`* —
  <https://doc.rust-lang.org/rustc/platform-support.html>.
- The rustc book, *Codegen options: linker* —
  <https://doc.rust-lang.org/rustc/codegen-options/index.html#linker>.
- Cargo, *Build scripts*, `rerun-if-changed` and `rerun-if-env-changed` —
  <https://doc.rust-lang.org/cargo/reference/build-scripts.html>.
- Cargo, *Artifact dependencies* (unstable) —
  <https://doc.rust-lang.org/cargo/reference/unstable.html#artifact-dependencies>.
- A spike of 2026-11-28 in the Dev Container: with the pinned Rust 1.100.1, a tokio program built
  for both musl targets with no C compiler, and neither result carried a program interpreter.
- The sizes of the binaries of version 0.7.1, read in `target/` on 2026-12-21.
- GitHub, *Events that trigger workflows*, `push` with `tags` filters, where `/` in a pattern
  matches the `/` of a tag —
  <https://docs.github.com/en/actions/writing-workflows/choosing-when-your-workflow-runs/events-that-trigger-workflows#push>.
- GitHub, *Deployment environments*, deployment branches and tags —
  <https://docs.github.com/en/actions/managing-workflow-runs-and-deployments/managing-deployments/managing-environments-for-deployment>.
- GitHub, *Using artifact attestations to establish provenance for builds* —
  <https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations/using-artifact-attestations-to-establish-provenance-for-builds>.
- GitHub CLI, `gh release create` and its `--verify-tag` —
  <https://cli.github.com/manual/gh_release_create>.
- SLSA, *Build provenance* — <https://slsa.dev/spec/v1.0/provenance>.

## Consequences

- Positive: `brood` of a release is one file that places the Brood Server, offline too.
- Positive: no trust anchor and no download is added. The bytes placed are those `brood` was built
  with.
- Positive: a release is `git tag -a version/X.Y.Z` and `git push origin version/X.Y.Z`. Nothing
  is typed twice, and the tag's message becomes the notes.
- Positive: Brood's release tags stand apart from the template's `vX.Y.Z`.
- Positive: a user downloads one archive that runs on any x86_64 Linux. The user checks it with
  `sha256sum -c`, and with `gh attestation verify` against the source ref
  `refs/tags/version/X.Y.Z`.
- Negative / trade-offs: `brood` of a release grows by about 6 MB, and holds a server for a target
  that a host may never meet.
- Negative / trade-offs: a build of a developer embeds nothing. Such a `brood` still needs the
  directory beside it or `BROOD_SERVER_DIR`.
- Negative / trade-offs: a dependency that grows C code breaks the build of the server. Clause 2
  turns that into a decision.
- Negative / trade-offs: the checks of clause 9 live in the workflow file the tag runs, so they
  stop a mistake, not a pusher who changed that file. The ruleset of clause 15 is what stops that.
- Negative / trade-offs: the environment's deployment rules and the ruleset are repository
  settings, which no check reads. The maintainer sets them for `version/*`.
- Negative / trade-offs: GitHub starts no workflow for a push of more than three tags at once,
  so a release tag is pushed alone.
- Negative / trade-offs: the version in `Cargo.toml` must move in a pull request before each
  release.
- Negative / trade-offs: the release workflow holds write rights, which the reference to its
  actions has to answer for
  ([SEC-actions-pinned-checked-by-adapter](SEC-actions-pinned-checked-by-adapter.md)).
- Follow-ups: embedding in every build, once Cargo allows it on stable.
- Follow-ups: builds for aarch64 hosts and macOS.

## Enforcement

The integration test `crates/brood-cli/tests/exec_tunnel.rs` runs the x86_64 binary in an image
built from `scratch`. `scripts/check-integration.sh` builds both targets through
`scripts/build-server.sh` before the tests run. Unit tests in `crates/brood-core/src/place.rs`
resolve the order of clause 6 and the message of clause 7. An ignored unit test of `brood-core`,
built with `BROOD_EMBED_SERVER_DIR` by `scripts/check-integration.sh`, finds both servers embedded
with no directory beside them. `scripts/test-check-integration.sh` checks that the ignored tests
build `brood` with the servers embedded.

`scripts/test-build-release.sh` runs `scripts/build-release.sh` against a fake `cargo`. It checks
each refusal of `--check-tag`:

- a version not of the form;
- a version not the workspace's;
- no tag `version/X.Y.Z`;
- a tag on another commit;
- no `main` fetched;
- a commit off `main`.

It checks the archive's layout, without a folder `brood-server/`. It checks its modes, its checksum
line, and that two packings of one build are the same. It checks that the build of `brood` names
the servers it embeds (clause 10). It, `exec_tunnel.rs`, the unit tests of `place.rs`, and
`scripts/test-check-integration.sh` cite this ADR with a `Verifies:` marker. `nuc gate` also runs
`scripts/build-release.sh --check-inputs`, which checks what a release needs without building.

**Not mechanically decidable:** clauses 8 and 13 to 15. The workflow's triggers, its attestation,
its rights, and its environment are read by no check. The review of each change to `release.yml`
checks them. The environment's deployment rules and the ruleset are repository settings.
