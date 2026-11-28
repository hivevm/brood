# OPS-server-linked-static-musl: The Brood Server is linked static for musl by rust-lld, without a C toolchain

- **Status:** 🟡 proposed
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-server/`, `.cargo/config.toml`, `scripts/build-server.sh`

## Context

The Brood Server runs in any Linux container on x86_64 or aarch64, with no runtime dependency in
it (Q-4, Q-5). A binary for the musl targets of Rust links the C library statically. Cross
compilation usually brings a C cross toolchain, a container such as `cross`, or Zig through
`cargo-zigbuild`.

The Brood Server and its dependencies are pure Rust. For pure Rust, the musl targets ship their own
C runtime objects, and the `rust-lld` linker that ships with the toolchain links them. On
2026-11-28, with Rust 1.100.1, a tokio program built for both musl targets this way, with no C
compiler involved. Both results carried no program interpreter.

## Decision

We will link the Brood Server for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`
with `rust-lld` from the pinned toolchain.

1. **Linker.** `.cargo/config.toml` must set `rust-lld` as the linker of both musl targets.
2. **Pure Rust.** `brood-server` must not depend on a crate that compiles C code.
3. **Script.** `scripts/build-server.sh` must build the release binary of `brood-server` for both
   targets.
4. **Static.** Each binary must run in an image that holds nothing but the binary.

**Out of scope:** other architectures; signing the binaries; the other crates, which build for the
host.

## Latitude

None.

## Alternatives considered

- **`cross`** — needs a container engine in the build, which the Dev Container does not have
  ([OPS-devcontainer-rust-without-engine](OPS-devcontainer-rust-without-engine.md)).
- **`cargo-zigbuild`** — brings Zig, a second toolchain to pin, for C code the server has none of.
- **A GNU C cross toolchain** — a package per architecture on every machine.

## Sources / Prior art

- The rustc book, *Platform support: `*-linux-musl`* —
  <https://doc.rust-lang.org/rustc/platform-support.html>.
- The rustc book, *Codegen options: linker* —
  <https://doc.rust-lang.org/rustc/codegen-options/index.html#linker>.
- The spike of 2026-11-28 in the Dev Container, as the Context describes.

## Consequences

- Positive: both binaries build with the pinned toolchain alone, in the Dev Container and in CI.
- Negative / trade-offs: a dependency that grows C code breaks the build of the server. Clause 2
  turns that into a decision.
- Follow-ups: none.

## Enforcement

The integration test of the first ticket runs the x86_64 binary in an image built from `scratch`
and cites this ADR with a `Verifies:` marker. The job `integration` builds both targets.
