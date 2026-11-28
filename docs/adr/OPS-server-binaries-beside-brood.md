# OPS-server-binaries-beside-brood: brood finds the Brood Server binaries in a directory beside itself

- **Status:** 🟡 proposed
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`

## Context

`brood` places a Brood Server that matches its own version, for the container's architecture
([SEC-brood-places-its-server](SEC-brood-places-its-server.md)). So `brood` has to carry two
binaries built for other targets than its own. Cargo cannot yet build a dependency for another
target on stable Rust. Its artifact dependencies are unstable, and the toolchain is pinned to
stable ([OPS-rust-workspace-with-cargo](OPS-rust-workspace-with-cargo.md)).

The simplest form that works on stable is a directory of binaries next to `brood`, as a release
archive would ship them. A test or a developer points `brood` at a build directory instead.

## Decision

We will look up each Brood Server binary in a server directory, by default
`<directory of brood>/brood-server/<target>/brood-server`.

1. **Default.** `brood-core` must look for the binary at
   `<directory of the brood binary>/brood-server/<target>/brood-server`.
2. **Override.** When the environment variable `BROOD_SERVER_DIR` is set, `brood-core` must look
   for the binary at `$BROOD_SERVER_DIR/<target>/brood-server` instead.
3. **Missing binary.** When the binary for the container's target is missing, `brood` must fail
   with a message that names the path it tried.

**Out of scope:** embedding the binaries into `brood`, which a superseding ADR may take up once
stable Cargo can build them; release archives.

## Latitude

None.

## Alternatives considered

- **Embedding with `include_bytes!` from a build script** — needs the server built first for both
  targets, which a build script of the same workspace cannot order on stable without recursion.
- **Downloading from a GitHub release** — needs network access and a release for every version a
  developer builds.
- **Cargo artifact dependencies** — unstable.

## Sources / Prior art

- Cargo, *Artifact dependencies* (unstable) —
  <https://doc.rust-lang.org/cargo/reference/unstable.html#artifact-dependencies>.

## Consequences

- Positive: a test hands `brood` a fresh build, and a release ships one archive.
- Negative / trade-offs: copying `brood` alone, without its directory, breaks placement until
  embedding comes.
- Follow-ups: embedding once Cargo allows it on stable.

## Enforcement

A unit test of `brood-core` resolves the path of clauses 1 and 2 and cites this ADR with a
`Verifies:` marker.
