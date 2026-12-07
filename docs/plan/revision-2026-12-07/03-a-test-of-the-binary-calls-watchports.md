# Ticket: A test of the Brood Server's binary calls WatchPorts on the binary's own runtime

## What to build

The runtime of the Brood Server's binary had no timer, and `WatchPorts` needs one; 12f9d16 added
it after the first review of PR #35. No test failed: the tests of `WatchPorts` run the service
under `#[tokio::test]`, whose runtime has every driver the features allow, and the one test of
the binary, `crates/brood-server/tests/stdio.rs`, calls no call that uses a timer.

Building `brood-server` on its own would not have caught it either. At 1f09301,
`cargo check -p brood-server` passes: tokio's `time` feature comes into the crate's own graph
through `tonic`'s `server`, `hyper-util`'s `tokio`, and `tower`'s `limit`. The fault was the
missing `enable_time()` of the runtime's builder, which only a run of the binary shows.

The test of the binary over its standard streams calls `WatchPorts`, and receives a port the
test opens. It fails without `builder.enable_time()` in `crates/brood-server/src/main.rs`.

## Acceptance criteria

- [ ] Given the binary serving its standard streams, when a client calls `WatchPorts` and the
  test listens on a TCP port, then the client receives that port within five seconds.
- [ ] Given the runtime's builder without `enable_time()`, then that test fails; the hand-off
  says it was checked.
- [ ] The test cites API-ports-found-and-forwarded with a `Verifies:` marker.

## Read first

- Touches: `crates/brood-server/tests/stdio.rs`, `crates/brood-server/src/main.rs`
- API-ports-found-and-forwarded §3; OPS-server-linked-static-musl.
- CONVENTIONS: the Brood Server builds only the drivers its mode needs; a test of a binary keeps
  its features.
- Seam: `crates/brood-server/tests/stdio.rs`.

## Blocked by

- None (can start immediately)

## Mode

unattended:
- a test decides its criteria;
- it adds one test to one crate, which one revert undoes;
- it touches neither the protocol nor the code of the server, and no ADR the harness keeps with
  the human;
- a wrong result shows as a red check, and the check without `enable_time()` proves it right.

Stop after two runs of `scripts/check-all.sh` that stay red.
