# OPS-server-embedded-in-brood: The Brood Server is linked static for musl without a C toolchain, and a release build of brood carries it embedded

- **Status:** 🟡 proposed
- **Date:** 2026-12-21
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-server/`, `.cargo/config.toml`, `scripts/build-server.sh`, `crates/brood-core/`, `crates/brood-cli/`
- **Supersedes:** [OPS-server-built-static-beside-brood](OPS-server-built-static-beside-brood.md)

## Context

The Brood Server runs in any Linux container on x86_64 or aarch64, with no runtime dependency in
it (Q-4, Q-5). The Brood Server and its dependencies are pure Rust. The musl targets ship their own
C runtime objects, and the `rust-lld` linker of the toolchain links them, with no C compiler
involved.

`brood` places a Brood Server that matches its own version, for the container's architecture
([SEC-servers-placed-and-pruned](SEC-servers-placed-and-pruned.md)). It uploads the binary's bytes
through the Backend. So `brood` carries two binaries built for other targets than its own.

OPS-server-built-static-beside-brood had `brood` find them in a directory beside itself, as the
release archive ships them. It left embedding to a later decision, because a build script of the
same Cargo workspace cannot build the server first on stable Rust. Copying `brood` alone broke
placement.

On 2026-12-21 the maintainer asked whether `brood` could download the Brood Server instead, into
its cache folder. Weighed against that, the maintainer chose to embed it. Forces:

- **The release script orders the builds.** `scripts/build-release.sh` builds both servers before
  `brood`. A build script of `brood-core` can embed files that exist when it runs, named by a
  variable. Cargo's ordering is not needed for that.
- **A developer builds often.** Embedding needs the servers built first, which a plain
  `cargo build` does not do. A developer and a test point `brood` at a build directory.
- **The size stays.** The two servers are about 3 MB each. The archive held them beside `brood`
  before, and `brood` holds them now.

## Decision

We will link the Brood Server static for both musl targets with `rust-lld`, and have a release
build of `brood` carry both binaries embedded.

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
8. **The release.** `scripts/build-release.sh` must build both servers first, and then `brood` with
   `BROOD_EMBED_SERVER_DIR` naming them.

**Out of scope:**

- other architectures;
- signing the binaries;
- a download of the Brood Server at run time;
- how the other crates are linked: they build for the host;
- the release archive, which
  [OPS-releases-with-one-binary](OPS-releases-with-one-binary.md) decides.

## Latitude

None.

## Alternatives considered

- **Beside `brood`, as before** — `brood` alone, copied or installed by a package, could place no
  server.
- **A download from the GitHub Release into the cache folder** — a single file too. It needs network
  access at the first start of each version, and a trust anchor: a binary that runs as root in the
  container would have to match a digest built into `brood`. It needs a release for every version
  a developer builds, and it fails offline.
- **Beside `brood`, with a download where it is missing** — it helps a `cargo install` alone, and
  brings every cost of the download.
- **Embedding in every build** — each `cargo build` of a developer would build the servers for two
  targets first, which a build script cannot order on stable.
- **Cargo artifact dependencies** — unstable.
- **`cross`, `cargo-zigbuild`, or a GNU C cross toolchain** — a container engine in the build, a
  second toolchain, or a package per architecture, for C code the server has none of.

## Sources / Prior art

- The rustc book, *Platform support: `*-linux-musl`* —
  <https://doc.rust-lang.org/rustc/platform-support.html>.
- Cargo, *Build scripts*, `rerun-if-changed` and `rerun-if-env-changed` —
  <https://doc.rust-lang.org/cargo/reference/build-scripts.html>.
- Cargo, *Artifact dependencies* (unstable) —
  <https://doc.rust-lang.org/cargo/reference/unstable.html#artifact-dependencies>.
- The sizes of the binaries of version 0.7.1, read in `target/` on 2026-12-21.

## Consequences

- Positive: `brood` of a release is one file that places the Brood Server, offline too.
- Positive: no trust anchor and no download is added. The bytes placed are those `brood` was built
  with.
- Negative / trade-offs: `brood` of a release grows by about 6 MB, and holds a server for a target
  that a host may never meet.
- Negative / trade-offs: a build of a developer embeds nothing. Such a `brood` still needs the
  directory beside it or `BROOD_SERVER_DIR`.
- Negative / trade-offs: a dependency that grows C code breaks the build of the server. Clause 2
  turns that into a decision.
- Follow-ups: embedding in every build, once Cargo allows it on stable.

## Enforcement

The integration test `crates/brood-cli/tests/exec_tunnel.rs` runs the x86_64 binary in an image
built from `scratch`. `scripts/check-integration.sh` builds both targets through
`scripts/build-server.sh` before the tests run. Unit tests in `crates/brood-core/src/place.rs`
resolve the order of clause 6 and the message of clause 7. An ignored unit test of `brood-core`,
built with `BROOD_EMBED_SERVER_DIR` by `scripts/check-integration.sh`, finds both servers embedded
with no directory beside them. Each cites this ADR with a `Verifies:` marker.
