# ARC-crates-depend-toward-proto: Five crates with a fixed dependency graph, the protocol at its root

- **Status:** ⚪ superseded by [ARC-crates-with-devcontainer-model](ARC-crates-with-devcontainer-model.md)
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/`, `Cargo.toml`

## Context

Brood has two sides across a trust boundary (*Threats*): `brood` on the host holds the Docker API,
and the Brood Server in a Workspace holds nothing of the host. The server must stay one small
static binary (Q-5). A server that links the Docker client, or a client that links the server's
PTY code, blurs that boundary and grows the binary.

The catalogue offers
[ports and adapters](../../.agents/skills/propose-adr/concepts/ports-and-adapters.md),
whose core-and-adapter split fits a domain that outlives its technologies. Brood's domain is thin
glue between technologies, so a technology-free core costs more indirection than it buys. What
matters is the direction between the five crates the first feature names, and `cargo metadata`
decides that direction exactly.

## Decision

We will split Brood into five crates whose dependencies point only along the allowed edges below.

1. **Crates.** The workspace holds these crates under `crates/`:
   - `brood-proto`: the gRPC service definitions and their generated code;
   - `brood-server`: the Brood Server, a library and its binary;
   - `brood-core`: the Backends, the placement of the Brood Server, and the Exec Tunnel;
   - `brood-client`: the gRPC client over an Exec Tunnel, with the Handshake;
   - `brood-cli`: the `brood` binary.
2. **Allowed edges.** A crate may depend on another workspace crate only along these edges:
   - `brood-server` → `brood-proto`;
   - `brood-client` → `brood-proto`;
   - `brood-cli` → `brood-core`, `brood-client`;
   - `brood-core` → none.
3. **Server.** `brood-server` must not depend on `bollard` or on any crate that talks to a
   container engine.
4. **New crates.** A new workspace crate must be added to the rule of clause 2 in the same change,
   by a superseding ADR.

**Out of scope:** the modules inside each crate; the dependencies of tests, which may use any
workspace crate as a dev-dependency.

## Latitude

None.

## Alternatives considered

- **Ports and adapters with a technology-free core** — more indirection than glue code needs.
- **No prescribed shape** — the trust boundary between host and Workspace would rest on review
  alone.
- **One crate with feature flags** — feature unification in a workspace build would link the
  Docker client into the server.

## Sources / Prior art

- Cargo, *cargo metadata* — <https://doc.rust-lang.org/cargo/commands/cargo-metadata.html>.
- Cargo, *Feature unification* —
  <https://doc.rust-lang.org/cargo/reference/features.html#feature-unification>.
- The catalogue entry
  [ports and adapters](../../.agents/skills/propose-adr/concepts/ports-and-adapters.md).

## Consequences

- Positive: the server binary cannot grow a Docker client by accident, and a ticket names the
  crate it works in.
- Negative / trade-offs: a type both client and core need lives in `brood-proto` or is passed
  across `brood-cli`.
- Follow-ups: where the UI fits into the graph.

## Enforcement

A structural test in `brood-cli` reads `cargo metadata` and fails on an edge between workspace
crates outside clause 2 and on `bollard` in the normal dependency tree of `brood-server`. It cites
this ADR with a `Verifies:` marker.
