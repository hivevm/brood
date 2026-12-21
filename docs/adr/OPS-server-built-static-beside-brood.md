# OPS-server-built-static-beside-brood: The Brood Server is linked static for musl without a C toolchain, and brood finds its binaries beside itself

- **Status:** ⚪ superseded by OPS-server-embedded-in-brood
- **Date:** 2026-12-21
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-server/`, `.cargo/config.toml`, `scripts/build-server.sh`, `crates/brood-core/`, `crates/brood-cli/`

## Context

The Brood Server runs in any Linux container on x86_64 or aarch64, with no runtime dependency in
it (Q-4, Q-5). A binary for the musl targets of Rust links the C library statically. Cross
compilation usually brings a C cross toolchain, a container such as `cross`, or Zig through
`cargo-zigbuild`.

The Brood Server and its dependencies are pure Rust. For pure Rust, the musl targets ship their own
C runtime objects, and the `rust-lld` linker that ships with the toolchain links them. With the
pinned Rust 1.100.1, a tokio program builds this way for both musl targets with no C compiler
involved, and neither result carries a program interpreter.

`brood` places a Brood Server that matches its own version, for the container's architecture
([SEC-servers-placed-and-pruned](SEC-servers-placed-and-pruned.md)). So `brood` carries two binaries
built for other targets than its own. Cargo cannot build a dependency for another target on stable
Rust: its artifact dependencies are unstable, and the toolchain is pinned to stable
([OPS-rust-workspace-without-protoc §1](OPS-rust-workspace-without-protoc.md)). The simplest form
that works on stable is a directory of binaries next to `brood`, as the release archive ships them
([OPS-releases-on-version-path-tags §4](OPS-releases-on-version-path-tags.md)). A test or a
developer points `brood` at a build directory instead.

## Decision

We will link the Brood Server for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`
with `rust-lld` from the pinned toolchain, and have `brood` look up each binary in a server
directory, by default `<directory of brood>/brood-server/<target>/brood-server`.

1. **Linker.** `.cargo/config.toml` must set `rust-lld` as the linker of both musl targets.
2. **Pure Rust.** `brood-server` must not depend on a crate that compiles C code.
3. **Script.** `scripts/build-server.sh` must build the release binary of `brood-server` for both
   targets.
4. **Static.** Each binary must run in an image that holds nothing but the binary.
5. **Default.** `brood-core` must look for the binary at
   `<directory of the brood binary>/brood-server/<target>/brood-server`.
6. **Override.** When the environment variable `BROOD_SERVER_DIR` is set, `brood-core` must look
   for the binary at `$BROOD_SERVER_DIR/<target>/brood-server` instead.
7. **Missing binary.** When the binary for the container's target is missing, `brood` must fail
   with a message that names the path it tried.

**Out of scope:**

- other architectures;
- signing the binaries;
- how the other crates are linked: they build for the host;
- embedding the binaries into `brood`, which a superseding ADR may take up once stable Cargo can
  build them;
- the release archive, which
  [OPS-releases-on-version-path-tags](OPS-releases-on-version-path-tags.md) decides.

## Latitude

None.

## Alternatives considered

- **`cross`** — needs a container engine in the build, which the Dev Container does not have
  ([OPS-engine-tests-decided-in-ci §3](OPS-engine-tests-decided-in-ci.md)).
- **`cargo-zigbuild`** — brings Zig, a second toolchain to pin, for C code the server has none of.
- **A GNU C cross toolchain** — a package per architecture on every machine.
- **Embedding with `include_bytes!` from a build script** — needs the server built first for both
  targets, which a build script of the same workspace cannot order on stable without recursion.
- **Downloading from a GitHub release** — needs network access and a release for every version a
  developer builds.
- **Cargo artifact dependencies** — unstable.

## Sources / Prior art

- The rustc book, *Platform support: `*-linux-musl`* —
  <https://doc.rust-lang.org/rustc/platform-support.html>.
- The rustc book, *Codegen options: linker* —
  <https://doc.rust-lang.org/rustc/codegen-options/index.html#linker>.
- Cargo, *Artifact dependencies* (unstable) —
  <https://doc.rust-lang.org/cargo/reference/unstable.html#artifact-dependencies>.
- A spike of 2026-11-28 in the Dev Container, as the Context describes.

## Consequences

- Positive: both binaries build with the pinned toolchain alone, in the Dev Container and in CI.
- Positive: a test hands `brood` a fresh build, and a release ships one archive.
- Negative / trade-offs: a dependency that grows C code breaks the build of the server. Clause 2
  turns that into a decision.
- Negative / trade-offs: copying `brood` alone, without its directory, breaks placement until
  embedding comes.
- Follow-ups: embedding once Cargo allows it on stable.

## Enforcement

The integration test `crates/brood-cli/tests/exec_tunnel.rs` runs the x86_64 binary in an image
built from `scratch` and cites this ADR with a `Verifies:` marker. `scripts/check-integration.sh`
builds both targets through `scripts/build-server.sh` before the tests run. A unit test in
`crates/brood-core/src/place.rs` resolves the path of clauses 5 and 6 and cites this ADR with a
`Verifies:` marker.
