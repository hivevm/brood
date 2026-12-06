# Ticket: The CLI drives Sessions from one module, testable without an engine

## What to build

`crates/brood-cli/src/main.rs` grew to about a thousand lines with persistent Sessions. Two loops
drive a Session there: `terminal()` for a terminal and `attached_process()` for a command. Each
handles its own signals, detach, takeover, and exit status. Opening a connection, which connects
the engine, resolves the target, opens a tunnel, and connects, is written out in seven commands.
The line of a Session in a listing, `(login shell)` or its command, is written three times.

Move the driving of a Session into a module of `brood-cli` of its own:
- one place that turns an end without an exit into brood's status, `Left`;
- one helper that opens a connection to the target;
- one formatter of a Session's line.

Make the loops take their streams and their connection by parameter, so that a test drives them
over an in-process server, in the pattern of `crates/brood-client/tests/sessions.rs`, without an
engine. Behaviour stays as it is.

Evidence:
- Three defects reached CI only, each a round of CI: the end of piped standard input detached, and
  a oneshot was polled again in the terminal loop (PR #29); the message of a closed local terminal
  was lost when the two loops' endings were unified (review of PR #31).
- The review of PR #29 found the restart listing exited Sessions, which the copy in `rm` did not
  share.

## Acceptance criteria

- [ ] Given the CLI's commands, when the code is read, then one function opens a connection to a
  target, one formats a Session's line, and one maps how brood left a Session to its status.
- [ ] Given an in-process server and piped standard input that ends, when the terminal loop runs a
  shell that exits with 3, then it ends with 3 and does not detach.
- [ ] Given a process Session, when the loop receives a takeover, a lost connection, or SIGTERM,
  then it ends with 1, 1, or 143, as `README.md` says.
- [ ] `scripts/check-all.sh` passes, and the engine tests of `exec_tunnel.rs` pass unchanged.

## Read first

- Touches: `crates/brood-cli/src/main.rs`, a new module under `crates/brood-cli/src/`,
  `crates/brood-cli/tests/`
- API-sessions-outlive-their-client §8; README, the exit statuses of a Session.
- CONVENTIONS: a loop of `select!` polls only what it may poll again.
- Seam: the in-process server of `crates/brood-client/tests/sessions.rs`.

## Blocked by

- None (can start immediately)

## Mode

unattended. Its criteria are decided by tests. It is a refactoring of one crate that one revert
undoes. It touches neither the protocol, the tunnel, nor the placement. A wrong result shows as a
red check or a red engine test in CI. Stop after two rounds of CI that stay red, and hand off with
the state written here.
