# Ticket: A broken tunnel reattaches for up to 30 seconds

## What to build

When the tunnel of an attached client breaks, the CLI's loops in `crates/brood-cli/src/session.rs`
open a new tunnel and attach to the same Session again, as a writer or a watcher as before.
- The pause between tries grows, and the whole try lasts up to 30 seconds.
- The user sees "reconnecting …" and, on success, the output that came meanwhile.
- After 30 seconds without success, brood detaches with 1, as today.
- A takeover, a signal, or the detach keys during the tries end them.

## Acceptance criteria

- [ ] Given an attached command whose tunnel breaks, when a new tunnel opens within 30 seconds,
  then brood attaches again, prints the output that came meanwhile, and ends with the command's
  status.
- [ ] Given a tunnel that cannot open again, then brood detaches after 30 seconds with 1 and says
  so.
- [ ] Given the tries in progress, when brood receives SIGTERM, then it leaves at once with 143.
- [ ] The tests drive the loops over an in-process server, with a connector the test controls.

## Read first

- Touches: `crates/brood-cli/src/session.rs`, `crates/brood-cli/src/main.rs`, `README.md`
- API-sessions-with-watchers §9; API-server-relay-and-stop-byte.
- G-19 of the specification.
- CONVENTIONS: a loop of `select!` polls only what it may poll again.
- Seam: the loops' tests in `crates/brood-cli/src/session.rs`.

## Blocked by

- docs/plan/sessions-and-ports/02-watch-a-session.md

## Mode

unattended:
- tests decide its criteria;
- it changes one module of `brood-cli`, which one revert undoes;
- it touches neither the protocol nor the tunnel's placement;
- a wrong result shows as a red test or a red engine test in CI.

Stop after two rounds of CI that stay red.
