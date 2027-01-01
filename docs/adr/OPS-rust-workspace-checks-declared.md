# OPS-rust-workspace-checks-declared: One Cargo workspace on a pinned stable Rust, its format, lint, build, and test each a check of `nuc.toml`, its protocol compiled without protoc

- **Status:** 🟡 proposed
- **Date:** 2027-01-01
- **Deciders:** Brood maintainers
- **Applies to:** `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `crates/`, `nuc.toml`, `.github/workflows/checks.yml`, the step of `.github/workflows/release.yml` that checks the workspace before the build
- **Supersedes:** [OPS-rust-workspace-checked-by-nuc](OPS-rust-workspace-checked-by-nuc.md)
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
no container engine
([OPS-engine-checks-gate-each-engine §3](OPS-engine-checks-gate-each-engine.md)), so a plain
`cargo test` there must pass without one.

The client and the Brood Server speak gRPC over the Exec Tunnel
([API-server-relay-and-listen-ports](API-server-relay-and-listen-ports.md)). `brood-proto` generates
its Rust code from Protocol Buffers with tonic's build crate. By default that build runs the
`protoc` compiler, a C++ binary the host must provide. The Dev Container and the CI runner ship
none, and a version that differs between machines changes the generated code.

`protox` is a Protocol Buffers compiler written in Rust. It produces the file descriptor set that
`tonic-prost-build` compiles from, so the build needs no binary outside Cargo. `brood-proto` uses
`protox` 0.10.0 and `tonic-prost-build` 0.14.9.

`nuc gate` runs the template's list and the checks of `nuc.toml`, locally and in CI
([NUC-checks-run-by-nuc §2](NUC-checks-run-by-nuc.md)). It runs no command of the README by
itself: a command runs in the gate only as the `run` of a `[[check]]` table. Its sensor
`nuc sense tests-kept` lists the test files deleted and the skip markers added since the base.

OPS-rust-workspace-checked-by-nuc ran the four commands through `scripts/check-build.sh`. The
script ran a fixed list: it ordered the commands only to stop at the first that failed, and it
prepared nothing but a message where `cargo` was missing. It carried a self-test, a table of
cases, a line of ShellCheck, and the copy of the template's bash library it sourced. A survey of
the bash scripts of the projects on the template (hivevm/brood#186) asks that such a script
become `[[check]]` tables.

`nuc gate` runs its checks at once, by default as many as the machine has processors. Cargo takes
a lock on the target directory, so two commands of the workspace that write there wait for each
other instead of colliding. The release workflow checks the workspace before it builds the archive
([OPS-release-is-one-static-archive §10](OPS-release-is-one-static-archive.md)). Its build part
holds `contents: read` alone and installs no `nuc`.

## Decision

We will build Brood as one Cargo workspace on a pinned stable Rust, whose format, lint, build, and
test `nuc.toml` declares as one check each. `brood-proto` compiles the protocol's `.proto` files
with `protox` and hands its descriptors to `tonic-prost-build`.

1. **Toolchain.** `rust-toolchain.toml` must pin one stable release with `clippy`, `rustfmt`, and
   the targets `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`.
2. **Workspace.** The root `Cargo.toml` must declare every crate under `crates/` as a member. The
   workspace must commit one `Cargo.lock`.
3. **Commands.** The README's **Build, Test & Run** names these commands:
   - build: `cargo build --workspace --locked`;
   - test: `cargo test --workspace --locked`;
   - lint: `cargo fmt --all --check` and
     `cargo clippy --workspace --all-targets --locked -- -D warnings`.
4. **Checks.** `nuc.toml` must declare each command of clause 3 as a `[[check]]` table of its own.
   - Each table's `run` must be the command itself, not a script that wraps it.
   - The CI check `build` of `checks.yml` must run the tables by `nuc gate --ci` after setting up
     the toolchain.
   - The release workflow must run each command of clause 3 as a step of its own before it builds
     the archive.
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
  [OPS-release-is-one-static-archive](OPS-release-is-one-static-archive.md) decides;
- checking the generated code into the tree.

## Latitude

- A sensor of the [catalogue's table](../../.agents/skills/propose-adr/concepts/toolchain.md) may
  join by a superseding ADR.

## Alternatives considered

- **The script `scripts/check-build.sh`, run by one table** — the decision of
  OPS-rust-workspace-checked-by-nuc, with every other clause as here. It stopped at the first
  failing command and named a missing `cargo`. Both only save a reader time, and they cost a
  script, its self-test, its table of cases, and the library it sources.
- **One table whose `run` is `sh -c` with the four commands joined by `&&`** — keeps the stop at
  the first failure, but is a script in a string of TOML that ShellCheck does not read.
- **The release workflow running the tables by `nuc gate --only`** — installs `nuc` in the part
  that builds the archive, and runs the template's list there too.
- **The build script run by `scripts/check-all.sh`** — the decision before v0.15.0 of the template,
  which removed both scripts.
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

- hivevm/brood#186, *Remove what the project no longer needs from its bash scripts*, a survey of
  2027-01-01 on nuc 0.16.14.
- `nuc gate --help` of nuc 0.16.13, read on 2027-01-01: `NUC_GATE_JOBS=<n> runs at most n checks
  at once, 1 one after another, by default as many as the machine has processors`.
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

- Positive: `nuc gate` names the command that failed by its label, and runs each beside the others.
- Positive: no script, self-test, or table of cases stands between a contributor and four commands
  of Cargo.
- Positive: `cargo build` is the whole build, on every machine and in CI.
- Negative / trade-offs: a failing format no longer stops the other three. A run reports every
  command that fails, and takes as long as the slowest.
- Negative / trade-offs: where `cargo` is missing, `nuc gate` reports the program it did not find,
  not the hint to install rustup.
- Negative / trade-offs: the pre-push hook skips the integration tests, so a change can pass locally
  and fail in the CI check `integration`.
- Negative / trade-offs: protox may lag behind a new feature of the Protocol Buffers language.
- Follow-ups: when the pinned release moves, and who moves it.

## Enforcement

`scripts/test-check-integration.sh`, the structural test `crates/brood-cli/tests/crate_graph.rs`,
and `crates/brood-proto/tests/generated.rs` cite this ADR with a `Verifies:` marker once it is
accepted. The rule `checks/declared` holds each table against the gate step of `checks.yml`. The
rule `github/check-lists` holds the CI check `build` and the required checks of `CONTRIBUTING.md`
together.

The CI check `build` runs on a runner without `protoc`, and the build of `brood-proto` there is the
test.

**Not mechanically decidable:** that each table's `run` is a command of clause 3, and that the
release workflow runs them. No rule compares a table or a step with the README. The review of a
change to `nuc.toml` or to the release workflow reads them.
