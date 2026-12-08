# Ticket: Propose one ADR for the ports between host and Workspace

## What to build

Three accepted ADRs decide the ports between host and Workspace, and the system contradicts the
oldest:

- API-forwards-held-by-daemon §4 says the Brood Server "listens on no port"; since
  SEC-host-ports-reachable-from-workspace it listens on the container's loopback for `Listen`.
- API-forwards-held-by-daemon §9 says "the daemon alone holds forwards", and
  API-forwards-held-by-daemon §11 that `brood forward` holds none; `brood forward --host-port`
  holds the host's ports while it runs (SEC-host-ports-reachable-from-workspace §3).
- Its Out of scope excludes "holding anything but forwards", and the daemon holds host ports.

API-host-browser-opened-for-ports adds the browser and `appPort`. A consolidating ADR, proposed
through `propose-adr`, supersedes the three: the daemon holds every port between host and
Workspace in both directions and opens the browser where asked, and `brood forward --host-port`
alone holds ports beside it. The comment of `forward` in `crates/brood-cli/src/main.rs`, which
says it holds none itself, follows the acceptance.

## Acceptance criteria

- [ ] Given the proposal, when the human decides it, then it is accepted or rejected, and on
  acceptance the three ADRs flip and their markers move by a map (`propose-adr` section 5).
- [ ] Given the accepted ADR, then `scripts/check-all.sh` passes and no clause of it contradicts
  `crates/brood-server/src/forward.rs` or `brood forward`.

## Read first

- Touches: `docs/adr/`, `crates/brood-cli/src/main.rs`
- API-forwards-held-by-daemon, API-host-browser-opened-for-ports,
  SEC-host-ports-reachable-from-workspace.
- The skill `propose-adr`.

## Blocked by

- None (can start immediately)

## Mode

with the human: an ADR is the human's to accept, and `docs/adr/` is kept with the maintainer.
