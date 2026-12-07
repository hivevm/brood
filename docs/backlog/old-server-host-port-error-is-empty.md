# A host port on a Brood Server that predates `Listen` is shown with an empty error

Observed while working the ticket `12-handbook-upgrade-says-what-an-old-server-lacks` of the
revision of 2026-12-07, by reading the code, not by a run.

- The server code that tonic generates in `brood-proto` answers an unknown call with the status
  `Unimplemented` and no `grpc-message`. A Brood Server of 0.2.0 answers `Listen` so.
- `reach_host_at` in `crates/brood-client/src/forward.rs` maps a failed `Listen` to
  `e.message()`, which is then empty.
- The daemon in `crates/brood-api/src/lib.rs` adds the hint "the Workspace's Brood Server
  predates it, `brood restart-server` starts the new one" only where the text contains
  `unimplemented`. So the hint is never shown, and the port's error is empty.
- `brood forward --host-port` in `crates/brood-cli/src/main.rs` ends with `host port <port>: `
  and nothing after it.

SEC-host-ports-reachable-from-workspace §1 says the unimplemented answer "is shown as the port's
error". No test runs `Listen` against a server without it.
