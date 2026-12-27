# ARC-crates-with-local-api: Seven crates with a fixed dependency graph, the local API a crate of its own

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/`, `Cargo.toml`

## Context

Brood has two sides across a trust boundary (*Threats*). `brood` on the host holds the Docker
API, and the Brood Server in a Workspace holds nothing of the host. The server must stay one small
static binary (Q-5). A server that links the Docker client, or a client that links the server's
PTY code, blurs that boundary and grows the binary.

Brood reads the Definition itself
([API-definition-subset-grown-by-adrs §1](API-definition-subset-grown-by-adrs.md)).
That reading is parsing and resolution: comments in JSON, variables, defaults, and a refusal of
unknown properties. None of it needs a container engine or an async runtime. Kept apart from the
engine, it is tested by plain unit tests, and a Kubernetes Backend can reuse it later.

Every UI drives Brood through a local HTTP and WebSocket API that `brood serve` offers
([API-ui-through-local-http-api](API-ui-through-local-http-api.md)). The server of that API needs
the Backends of `brood-core` and the client of `brood-client`, and it carries the web UI. Kept in
a crate of its own, it is tested without the CLI, and it can later run as a service of its own.

Brood's domain is thin glue between technologies. What matters is the direction of the edges
between its crates, and `cargo metadata` decides that direction exactly.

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

- **Five crates with the protocol at the root** — an earlier decision held `brood-proto`,
  `brood-server`, `brood-core`, `brood-client`, and `brood-cli`, with `brood-core` a leaf. It did
  not stand once Brood read the Definition itself, which needed a crate without an engine.
- **Six crates with the definition model a leaf** — a later decision added `brood-devcontainer`
  under `brood-core`. It did not stand once every UI reached Brood through a local API, which
  needed a crate of its own.
- **Ports and adapters with a technology-free core** — the
  [catalogue](../../.agents/skills/propose-adr/concepts/ports-and-adapters.md) entry fits a domain
  that outlives its technologies. Brood's glue code would pay more indirection than it gains.
- **No prescribed shape** — the trust boundary between host and Workspace would rest on review
  alone.
- **One crate with feature flags** — feature unification in a workspace build would link the
  Docker client into the server.
- **The definition model as a module of `brood-core`** — one crate fewer, but the model would
  compile with `bollard` and `tokio`, and nothing would keep engine calls out of it.
- **The model with engine access, starting the container itself** — two crates would then hold
  engine code, and the Backend trait would no longer be the one path to an engine.
- **The server of the API as a module of `brood-cli`** — no crate more, but the API would be
  woven into the CLI, and a service of its own would first have to cut it out.
- **The web UI in a crate of its own, apart from the API** — the files of a web UI depend on no
  crate, so a crate of their own enforces nothing that
  [API-ui-through-local-http-api §1](API-ui-through-local-http-api.md) does not.

## Sources / Prior art

- Cargo, *cargo metadata* — <https://doc.rust-lang.org/cargo/commands/cargo-metadata.html>.
- Cargo, *Feature unification* —
  <https://doc.rust-lang.org/cargo/reference/features.html#feature-unification>.
- The catalogue entry
  [ports and adapters](../../.agents/skills/propose-adr/concepts/ports-and-adapters.md).

## Consequences

- Positive: the server binary cannot grow a Docker client by accident, and a ticket names the
  crate it works in.
- Positive: the reading of a Definition is tested without an engine, and a later Backend reuses
  it.
- Positive: the API is tested without the CLI, and can later run as a service of its own.
- Negative / trade-offs: a type both client and core need lives in `brood-proto` or is passed
  across `brood-cli` or `brood-api`.
- Negative / trade-offs: `brood-core` translates the model into Docker calls, one more mapping to
  keep in step.
- Negative / trade-offs: the web UI's files compile into the `brood` binary.
- Follow-ups: a binary of its own for the API, should remote access come.

## Enforcement

The structural test `crates/brood-cli/tests/crate_graph.rs` reads `cargo metadata`. It fails on
an edge between workspace crates outside clause 2. It also fails on `bollard` or `kube` in the
normal dependency tree of `brood-server`, and on `bollard`, `kube`, or `tokio` in that of
`brood-devcontainer`. It cites this ADR with a `Verifies:` marker.
