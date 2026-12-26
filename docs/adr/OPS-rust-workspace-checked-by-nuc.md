# OPS-rust-workspace-checked-by-nuc: One Cargo workspace on a pinned stable Rust, checked by cargo, clippy, and rustfmt through `nuc gate`, its protocol compiled without protoc

- **Status:** 🟢 accepted
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `crates/`, `scripts/check-build.sh`, `nuc.toml`, `.github/workflows/checks.yml`
- **Supersedes:** [OPS-rust-workspace-without-protoc](OPS-rust-workspace-without-protoc.md)
- **Role:** toolchain

## Context

The specification fixes Rust, one pinned toolchain, and one lockfile (*Constraints*). The Brood
Server is a static binary for two architectures (Q-4, Q-5), and the client speaks gRPC to it (G-1).
The catalogue entry [toolchain](../../.agents/skills/propose-adr/concepts/toolchain.md) offers three
forms, and two weigh here:

- *The linter's own rules first*: clippy and rustfmt ship with the toolchain.
- *One tool per kind*: it adds a dependency check, which pays once the crate graph has a rule to
  hold ([ARC-crates-with-local-api](ARC-crates-with-local-api.md)). A test over `cargo metadata`
  holds that rule, so no further tool is needed for it.

`rust-toolchain.toml` pins the stable release 1.100.1, released on 2026-11-25. The Dev Container has
no container engine ([OPS-engines-gated-by-nuc §3](OPS-engines-gated-by-nuc.md)), so a plain
`cargo test` there must pass without one.

The client and the Brood Server speak gRPC over the Exec Tunnel
([API-server-relay-and-listen-ports](API-server-relay-and-listen-ports.md)). `brood-proto` generates
its Rust code from Protocol Buffers with tonic's build crate. By default that build runs the
`protoc` compiler, a C++ binary the host must provide. The Dev Container and the CI runner ship
none, and a version that differs between machines changes the generated code.

`protox` is a Protocol Buffers compiler written in Rust. It produces the file descriptor set that
`tonic-prost-build` compiles from, so the build needs no binary outside Cargo. `brood-proto` uses
`protox` 0.10.0 and `tonic-prost-build` 0.14.9.

OPS-rust-workspace-without-protoc decided this. Its clause 4 has `scripts/check-all.sh` invoke the
build script, and its clause 6 names `scripts/sensor-tests-kept.sh`. The template release v0.15.0
removed both scripts. `nuc gate` runs the checks of `nuc.toml` instead
([NUC-checks-run-by-nuc §2](NUC-checks-run-by-nuc.md)). So this ADR restates the decision whole.
Clauses 1 to 8 keep their numbers, so that a citation of a clause moves by its identifier alone.
Only clauses 4 and 6 change.

## Decision

We will build Brood as one Cargo workspace on a pinned stable Rust, with one script that runs
format, lint, build, and test. `brood-proto` compiles the protocol's `.proto` files with `protox`
and hands its descriptors to `tonic-prost-build`.

1. **Toolchain.** `rust-toolchain.toml` must pin one stable release with `clippy`, `rustfmt`, and
   the targets `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`.
2. **Workspace.** The root `Cargo.toml` must declare every crate under `crates/` as a member. The
   workspace must commit one `Cargo.lock`.
3. **Commands.** The README's **Build, Test & Run** names these commands:
   - build: `cargo build --workspace --locked`;
   - test: `cargo test --workspace --locked`;
   - lint: `cargo fmt --all --check` and
     `cargo clippy --workspace --all-targets --locked -- -D warnings`.
4. **Runner.** `scripts/check-build.sh` must run the commands of clause 3. A `[[check]]` table of
   `nuc.toml` must run it. The CI check `build` of `checks.yml` must run it by `nuc gate --ci` after
   setting up the toolchain.
5. **Integration tests.** A test that needs a container engine must be marked `#[ignore]` with the
   reason `needs a container engine`. The CI check `integration` of `checks.yml` must run these
   tests with `cargo test --workspace --locked -- --ignored`.
6. **Sensors.** The sensors are these, by kind:
   - behaviour: the tests and their `Verifies:` markers;
   - maintainability: clippy with `-D warnings`, rustc's `dead_code`, and `nuc sense tests-kept`;
   - architecture fitness: the structural test of
     [ARC-crates-with-local-api](ARC-crates-with-local-api.md).
7. **The protocol's compiler.** The build script of `brood-proto` must compile the `.proto` files
   with `protox`.
8. **No protoc.** The build must not require a `protoc` binary on the `PATH` or in `PROTOC`.

**Out of scope:**

- mutation testing, duplication detection, and `cargo-deny`, which a design revision may add;
- how the Brood Server is linked for its targets, which
  [OPS-server-built-static-beside-brood](OPS-server-built-static-beside-brood.md) decides;
- checking the generated code into the tree.

## Latitude

- A sensor of the [catalogue's table](../../.agents/skills/propose-adr/concepts/toolchain.md) may
  join by a superseding ADR.

## Alternatives considered

- **Keep OPS-rust-workspace-without-protoc as it reads** — no new record. Its clause 4 can never
  hold again, since the runner it names is gone.
- **One tool per kind from the start** — `cargo-deny`, jscpd, and cargo-mutants before any code
  showed which mistakes agents make here.
- **The nightly channel** — unstable features such as artifact dependencies would let the CLI embed
  the server. The specification asks for one pinned toolchain, and nightly moves daily.
- **The integration tests in a separate crate without `#[ignore]`** — a plain `cargo test` would
  then fail in the Dev Container, which has no engine.
- **`protoc` from the system** — a binary per machine, of a version nobody pins.
- **`protoc-bin-vendored`** — pins a binary per platform in a crate, and still runs a foreign binary
  in the build.
- **Generated code checked into the tree** — a second source of truth beside the `.proto` files.

## Sources / Prior art

- The template's release notes of v0.15.0 and v0.16.0 —
  <https://github.com/hivevm/nuc/releases/tag/v0.15.0>,
  <https://github.com/hivevm/nuc/releases/tag/v0.16.0>.
- Rust release channel manifest — <https://static.rust-lang.org/dist/channel-rust-stable.toml>, read
  on 2026-11-28: `rust 1.100.1 (2026-11-25)`.
- rustup, *Overrides: the toolchain file* —
  <https://rust-lang.github.io/rustup/overrides.html#the-toolchain-file>.
- Cargo, *Workspaces* — <https://doc.rust-lang.org/cargo/reference/workspaces.html>.
- The catalogue entry [toolchain](../../.agents/skills/propose-adr/concepts/toolchain.md).
- protox — <https://github.com/andrewhickman/protox>, release 0.10.0 on crates.io, read on
  2026-11-28.
- tonic-prost-build — <https://docs.rs/tonic-prost-build>, release 0.14.9 on crates.io, read on
  2026-11-28.

## Consequences

- Positive: a contributor and CI run the same four commands through one script, and the toolchain
  file pins them.
- Positive: `cargo build` is the whole build, on every machine and in CI.
- Negative / trade-offs: the pre-push hook skips the integration tests, so a change can pass locally
  and fail in the CI check `integration`.
- Negative / trade-offs: protox may lag behind a new feature of the Protocol Buffers language.
- Follow-ups: when the pinned release moves, and who moves it.

## Enforcement

`scripts/test-check-build.sh`, `scripts/test-check-integration.sh`, and the structural test
`crates/brood-cli/tests/crate_graph.rs` cite this ADR with a `Verifies:` marker from its acceptance
on. The rule `checks/declared` holds the table against the gate step of `checks.yml`. The rule
`github/check-lists` holds the CI check `build` and the required checks of `CONTRIBUTING.md`
together.

The CI check `build` runs on a runner without `protoc`, and the build of `brood-proto` there is the
test. The test `crates/brood-proto/tests/generated.rs` checks the generated service and cites this
ADR with a `Verifies:` marker from its acceptance on.
