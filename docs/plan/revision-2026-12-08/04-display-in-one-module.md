# Ticket: The host's display is handled in the module `display`

## What to build

The display is spread over two modules. `display.rs` reads the host; `workspace.rs` holds
`wants_display`, `give_display`, `refresh_cookie`, `DisplayReader` (whose `Eq` is always true),
`host_display`, about 50 lines of branches inside `up_with`, and the cookie's removal in
`remove`. The review of #48 found three faults across both files (a definition's display failing
a start, the cookie's lifetime, `--display` dropped for a local folder), all fixed in 20a29dd.

What gives a container the display moves into `display`; `up_with` and `remove` call it once
each.

## Acceptance criteria

- [ ] Given the tests of the display, when they run after the move, then they pass unchanged.
- [ ] Given `workspace.rs`, then it names no Wayland, X11, or cookie detail, and calls `display` at
  most once in `up_with` and once in `remove`.
- [ ] Given `DisplayReader`, then it is gone or its `Eq` compares something.

## Read first

- Touches: `crates/brood-core/src/display.rs`, `crates/brood-core/src/workspace.rs`
- SEC-host-display-for-workspace.

## Blocked by

- None (can start immediately)

## Mode

with the human: the cookie is a credential mounted into a Workspace, which
OPS-agents-work-tickets-in-parallel clause 6 keeps with the maintainer.
