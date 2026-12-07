# Ticket: The handbook's upgrade says what an old Brood Server lacks, and its examples print what ran

## What to build

The handbook's chapter *Upgrading* says when `brood restart-server` is needed, for the versions
that exist. Its example outputs print what a real run of the current version prints.

Today the chapter says that `brood` refuses where a Workspace's server runs another protocol, and
shows an upgrade from 0.2.0 at protocol 6 to 0.3.0 at protocol 7. Version 0.3.0 kept protocol 6:
its new calls, such as `Listen` and `Accept`, break no older client
(SEC-host-ports-reachable-from-workspace §1). So after an upgrade from 0.2.0, `brood` does not
refuse. A running Workspace keeps the old server, which answers the new calls as unimplemented,
until `brood restart-server`. The chapter tells the user nothing of that. The first Workspace's
example prints `brood-server 0.2.0` too.

Evidence, from the design revision of `user-handbook`:

- The hand-off of the handbook's pull request named it as unsure: the example outputs were
  written for the release to come, not taken from a run. Its review fixed "the versions and the
  protocol of the examples" in 9a5b68d.
- The release 0.3.0 made the upgrade's example wrong without touching it, since nothing ties an
  example to the version it shows.

## Acceptance criteria

- [ ] Given the chapter *Upgrading*, when a user upgrades from 0.2.0, then it says that a running
      Workspace keeps the old Brood Server without a refusal, what it lacks there, and that
      `brood restart-server` takes up the new one.
- [ ] Given the handbook's example outputs, when a reader compares them with `brood` of the
      version in `Cargo.toml`, then each version and protocol it shows is one that exists, or a
      placeholder such as `<version>`.
- [ ] Given a later release that changes `PROTOCOL_VERSION` or the version, when the tests run,
      then either the examples need no change, or a test of `crates/brood-cli/tests/handbook.rs`
      fails naming the stale line. The maintainer picks which.

## Read first

- Touches: `docs/HANDBOOK.md`, `crates/brood-cli/tests/handbook.rs`
- The handbook's chapters 3 and 11; `restart` in `crates/brood-cli/src/main.rs`;
  `PROTOCOL_VERSION` in `crates/brood-proto/src/lib.rs`.
- SEC-host-ports-reachable-from-workspace §1; API-server-relay-and-stop-byte §9.

## Blocked by

- None (can start immediately)

## Mode

with the human: whether examples show real versions or placeholders, and whether a test holds
them, is the maintainer's choice.

Decided by the maintainer on 2026-12-07: the examples show placeholders such as `<version>` and
`<protocol>`, and no test holds them.
