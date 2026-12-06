# Ticket: Remove the folders of old Brood Servers

## What to build

After `brood-core` placed the Brood Server of this version, it runs `brood-server prune` as root
through the Backend. The prune removes each folder under `/opt/brood/` that no `brood-server
serve` process runs from, its own folder excepted.

## Acceptance criteria

- [ ] Given a folder of another version under `/opt/brood/` that no server runs from, when a tunnel
  opens, then the folder is gone.
- [ ] Given a running server of another version, then its folder stays.
- [ ] Given an image whose root is not reachable, as a rootless engine may have it, then the prune
  fails without failing the tunnel, and names why on standard error.

## Read first

- Touches: `crates/brood-server/src/main.rs`, `crates/brood-server/src/daemon.rs`,
  `crates/brood-core/src/place.rs`, `docs/ARCHITECTURE.md`
- SEC-server-placed-by-digest; API-server-relay-and-stop-byte.
- G-22 of the specification.
- Seam: the placement tests of `crates/brood-core/src/place.rs` with the fake Backend; a unit test
  of the prune over a temporary folder.

## Blocked by

- None (can start immediately), once the plan has merged.

## Mode

with the human: it changes the placement of the Brood Server, which
OPS-agents-work-tickets-in-parallel never works unattended.
