# ARC-crates-with-local-api: Seven crates with a fixed dependency graph, the local API a crate of its own

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/`, `Cargo.toml`
- **Supersedes:** [ARC-crates-with-devcontainer-model](ARC-crates-with-devcontainer-model.md)

## Context

ARC-crates-with-devcontainer-model fixed six crates and the edges between them. Its clause 5 asks
that a new crate enter the graph through a superseding ADR.

Every UI drives Brood through a local HTTP and WebSocket API that `brood serve` offers
([API-ui-through-local-http-api](API-ui-through-local-http-api.md)). The server of that API needs
the Backends of `brood-core` and the client of `brood-client`, and it carries the web UI. Kept
in a crate of its own, it is tested without the CLI, and it can later run as a service of its
own.

The reasons of the superseded ADR stand: the definition model stays a leaf without an engine, the
trust boundary keeps the Docker client out of the server, and `cargo metadata` decides the
direction of each edge exactly.

## Decision

We will split Brood into seven crates whose dependencies point only along the allowed edges below.

1. **Crates.** The workspace holds these crates under `crates/`:
   - `brood-proto`: the gRPC service definitions and their generated code;
   - `brood-server`: the Brood Server, a library and its binary;
   - `brood-devcontainer`: finds, parses, and resolves a `devcontainer.json` into a model;
   - `brood-core`: the Backends, the start of a Workspace from the model, the placement of the
     Brood Server, and the Exec Tunnel;
   - `brood-client`: the gRPC client over an Exec Tunnel, with the Handshake;
   - `brood-api`: the local HTTP and WebSocket API of `brood serve`, with the web UI embedded;
   - `brood-cli`: the `brood` binary.
2. **Allowed edges.** A crate may depend on another workspace crate only along these edges:
   - `brood-server` → `brood-proto`;
   - `brood-client` → `brood-proto`;
   - `brood-core` → `brood-devcontainer`;
   - `brood-api` → `brood-core`, `brood-client`;
   - `brood-cli` → `brood-core`, `brood-client`, `brood-api`;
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

- **The server as a module of `brood-cli`** — no crate more, but the API would be woven into the
  CLI, and a service of its own would first have to cut it out.
- **The web UI in a crate of its own, apart from the API** — the files of a web UI depend on no
  crate, so a crate of their own enforces nothing that clause 1 of
  [API-ui-through-local-http-api](API-ui-through-local-http-api.md) does not.
- **The definition model as a module of `brood-core`**, as weighed in the superseded ADR — the
  model would compile with bollard and tokio.

## Sources / Prior art

- Cargo, *cargo metadata* — <https://doc.rust-lang.org/cargo/commands/cargo-metadata.html>.
- The superseded [ARC-crates-with-devcontainer-model](ARC-crates-with-devcontainer-model.md).

## Consequences

- Positive: the API is tested without the CLI, and can later run as a service of its own.
- Negative / trade-offs: one crate more, whose web UI files compile into the `brood` binary.
- Follow-ups: a binary of its own for the API, should remote access come.

## Enforcement

The structural test in `brood-cli` reads `cargo metadata`. It fails on an edge between workspace
crates outside clause 2. It also fails on `bollard` in the normal dependency tree of
`brood-server`, and on `bollard` or `tokio` in that of `brood-devcontainer`. It cites this ADR
with a `Verifies:` marker.
