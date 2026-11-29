# ARC-crates-with-devcontainer-model: Six crates with a fixed dependency graph, the definition model a leaf without engine

- **Status:** ⚪ superseded by [ARC-crates-with-local-api](ARC-crates-with-local-api.md)
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/`, `Cargo.toml`
- **Supersedes:** [ARC-crates-depend-toward-proto](ARC-crates-depend-toward-proto.md)

## Context

ARC-crates-depend-toward-proto fixed five crates and the edges between them. Its clause 4 asks
that a new crate enter the graph through a superseding ADR.

Brood now reads `devcontainer.json` itself
([API-brood-interprets-devcontainer-json](API-brood-interprets-devcontainer-json.md)). That
reading is parsing and resolution: comments in JSON, variables, defaults, and a refusal of unknown
properties. None of it needs a container engine or an async runtime. Kept apart from the engine,
it is tested by plain unit tests, and the Kubernetes Backend can reuse it later.

The reasons of the superseded ADR stand. The trust boundary between host and Workspace keeps the
Docker client out of the server, and `cargo metadata` decides the direction of each edge exactly.

## Decision

We will split Brood into six crates whose dependencies point only along the allowed edges below.

1. **Crates.** The workspace holds these crates under `crates/`:
   - `brood-proto`: the gRPC service definitions and their generated code;
   - `brood-server`: the Brood Server, a library and its binary;
   - `brood-devcontainer`: finds, parses, and resolves a `devcontainer.json` into a model;
   - `brood-core`: the Backends, the start of a Workspace from the model, the placement of the
     Brood Server, and the Exec Tunnel;
   - `brood-client`: the gRPC client over an Exec Tunnel, with the Handshake;
   - `brood-cli`: the `brood` binary.
2. **Allowed edges.** A crate may depend on another workspace crate only along these edges:
   - `brood-server` → `brood-proto`;
   - `brood-client` → `brood-proto`;
   - `brood-core` → `brood-devcontainer`;
   - `brood-cli` → `brood-core`, `brood-client`;
   - `brood-devcontainer` → none.
3. **Server.** `brood-server` must not depend on `bollard` or on any crate that talks to a
   container engine.
4. **Model.** `brood-devcontainer` must not depend on `bollard`, `tokio`, or any crate that talks
   to a container engine.
5. **New crates.** A new workspace crate must be added to the rule of clause 2 in the same change,
   by a superseding ADR.

**Out of scope:** the modules inside each crate; the dependencies of tests, which may use any
workspace crate as a dev-dependency.

## Latitude

None.

## Alternatives considered

- **The definition model as a module of `brood-core`** — one crate fewer, but the model would
  compile with bollard and tokio, and nothing would keep engine calls out of it.
- **The model with engine access, starting the container itself** — two crates would then hold
  engine code, and the Backend trait would no longer be the one path to an engine.
- **Ports and adapters with a technology-free core**, as weighed in the superseded ADR — more
  indirection than glue code needs.

## Sources / Prior art

- Cargo, *cargo metadata* — <https://doc.rust-lang.org/cargo/commands/cargo-metadata.html>.
- The superseded [ARC-crates-depend-toward-proto](ARC-crates-depend-toward-proto.md).

## Consequences

- Positive: the reading of a definition is tested without an engine, and a later Backend reuses
  it.
- Negative / trade-offs: `brood-core` translates the model into Docker calls, one more mapping to
  keep in step.
- Follow-ups: where the UI fits into the graph.

## Enforcement

The structural test in `brood-cli` reads `cargo metadata`. It fails on an edge between workspace
crates outside clause 2. It also fails on `bollard` in the normal dependency tree of
`brood-server`, and on `bollard` or `tokio` in that of `brood-devcontainer`. It cites this ADR
with a `Verifies:` marker.
