# OPS-protos-compiled-without-protoc: The protocol is compiled by protox in Rust, without a protoc binary

- **Status:** 🟢 accepted
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`

## Context

The client and the Brood Server speak gRPC over the Exec Tunnel
([API-server-relay-and-listen-ports](API-server-relay-and-listen-ports.md)). `brood-proto` generates
its Rust code from Protocol Buffers with tonic's build crate. By default that build runs the
`protoc` compiler, a C++ binary the host must provide. The Dev Container and the CI runner ship
none, and a version that differs between machines changes the generated code.

`protox` is a Protocol Buffers compiler written in Rust. It produces the file descriptor set that
`tonic-prost-build` compiles from, so the build needs no binary outside Cargo. `brood-proto` uses
`protox` 0.10.0 and `tonic-prost-build` 0.14.9.

## Decision

We will compile the protocol's `.proto` files with `protox` in the build script of `brood-proto`,
and hand its descriptors to `tonic-prost-build`.

1. **Compiler.** The build script of `brood-proto` must compile the `.proto` files with `protox`.
2. **No protoc.** The build must not require a `protoc` binary on the `PATH` or in `PROTOC`.

**Out of scope:** checking the generated code into the tree.

## Latitude

None.

## Alternatives considered

- **`protoc` from the system** — a binary per machine, of a version nobody pins.
- **`protoc-bin-vendored`** — pins a binary per platform in a crate, and still runs a foreign binary
  in the build.
- **Generated code checked into the tree** — a second source of truth beside the `.proto` files.

## Sources / Prior art

- protox — <https://github.com/andrewhickman/protox>, release 0.10.0 on crates.io, read on
  2026-11-28.
- tonic-prost-build — <https://docs.rs/tonic-prost-build>, release 0.14.9 on crates.io, read on
  2026-11-28.

## Consequences

- Positive: `cargo build` is the whole build, on every machine and in CI.
- Negative / trade-offs: protox may lag behind a new feature of the Protocol Buffers language.
- Follow-ups: none.

## Enforcement

The CI check `build` runs on a runner without `protoc`, and the build of `brood-proto` there is the
test. The test `crates/brood-proto/tests/generated.rs` checks the generated service and cites this
ADR with a `Verifies:` marker.
