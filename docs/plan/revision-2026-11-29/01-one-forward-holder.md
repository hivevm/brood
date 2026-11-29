# Ticket: One holder of a Workspace's forwards, for `brood forward` and `brood serve`

## What to build

`brood forward` and `brood serve` hold a Workspace's forwards through one function of
`brood-client`, so that a fix to how forwards open, are watched, and close reaches both. The lookup
of `brood forward [<name>]`, a Workspace's name first and otherwise a container, moves into
`brood-core` beside `workspace::resolve`, with a test on the fake Backend.

Found by the design revision of the spec nuc-definitions. The evidence:

- The review of ticket 04 found, as a must-fix, that `brood serve` left a stopped Workspace's
  listeners bound. The CLI's copy of the holder had its own watch; the API's copy needed the fix
  apart.
- `brood forward <name>` answered 404 in the integration job alone: the name went where a
  container was looked up. No test without an engine covers the lookup, so the fault cost a round
  of CI.

## Acceptance criteria

- [ ] Given a `Session` and the ports of a Workspace, when the holder opens them, then it returns
  a result per port: open, or the error that keeps it closed, such as a taken host port. Once
  the caller has the results, it serves the open ports, and closes every listener once the
  tunnel's ping fails or the caller drops it. A test in `crates/brood-client/tests/` decides it
  over `tokio::io::duplex`, after the pattern of `forward.rs`.
- [ ] Given `brood serve` and a tunnel that fails to open, when it holds the Workspace's forwards,
  then it shows the error per port and tries the tunnel again, as `hold_workspace` does today,
  decided by a test of `crates/brood-api/tests/`.
- [ ] Given `brood forward`, when a result names a taken port, then it ends before it serves any
  port, naming the port, as it does today; API-ports-forwarded-through-tunnel §5 asks the name.
  Given `brood serve`, it serves the open ports and shows the error of each taken one, as clause
  6 of that ADR asks.
- [ ] Given the CLI and the API, when either holds forwards, then each calls that holder, and
  neither keeps a watch loop of its own.
- [ ] Given a Workspace named `a` whose container is named otherwise, when the lookup of
  `brood forward` gets `a`, then it returns the Workspace's container; given a container's name
  that no Workspace holds, then it returns that name. A test on the fake Backend decides both.
- [ ] Given the existing integration test of `brood forward`, when CI runs it, then it passes
  unchanged.

## Read first

- Touches: `crates/brood-client/src/forward.rs`, `crates/brood-client/tests/`,
  `crates/brood-cli/src/main.rs`, `crates/brood-api/src/lib.rs`, `crates/brood-api/tests/`,
  `crates/brood-core/src/workspace.rs`
- API-ports-forwarded-through-tunnel, clauses 5 to 7.
- The test pattern of `docs/ARCHITECTURE.md`; `crates/brood-client/tests/forward.rs`.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the tests above decide it; the integration test of `brood forward` stays as it is;
- its scope is the holder and the lookup, and a wrong result costs one revert;
- it changes neither the protocol nor the placement of the Brood Server, which
  OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer; forwards ride the Exec Tunnel,
  so the maintainer settles whether this Mode stands before a claim;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session
  claims it only while fewer than two tickets worked by an agent are open;
- a wrong result shows as a red integration job or a forward that stays bound; the revert undoes it;
- the stop: where the holder needs a change to `brood-proto` or to `open_tunnel`, or after two
  red CI runs of the integration job, the session leaves its state here and hands off.
