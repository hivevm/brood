# Ticket: A mount reaches a host path by one rule

## What to build

Whether a mount reaches a host path, a bind or a volume named by an absolute path, is written
three times: for SELinux in `crates/brood-core/src/lib.rs`, for the engine's socket in
`socket.rs`, and for the logins in `claude.rs`. The copies drifted: f2e17b2, answering the review
of #55, brought the SELinux copy in line with the other two. Cleaning `.` and `..` is written
twice with different results for a leading `..` (`normal` of `brood-devcontainer`'s `build`,
`claude::resolved`), and a mount's target is compared by two rules (`claude::normal`,
`merge_mounts`).

One function of `brood-core` decides the host path of a mount; the three refusals use it. One
cleaning of a path serves both crates, or the difference is named where it is used.

## Acceptance criteria

- [ ] Given a bind, a volume named by an absolute path, and a named volume, when the one function
  reads each, then it names the first two as host paths and the third as none; a unit test
  decides it.
- [ ] Given `lib.rs`, `socket.rs`, and `claude.rs`, then each calls that function.
- [ ] Given the tests of SEC-selinux-off-for-host-paths, SEC-logins-shared-with-local-sources, and
  the socket's refusal, then they pass unchanged.

## Read first

- Touches: `crates/brood-core/src/lib.rs`, `crates/brood-core/src/socket.rs`,
  `crates/brood-core/src/claude.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-devcontainer/src/build.rs`
- SEC-selinux-off-for-host-paths, SEC-logins-shared-with-local-sources.

## Blocked by

- None (can start immediately)

## Mode

with the human: the refusal of the logins guards the mounts of credentials, which
OPS-agents-work-tickets-in-parallel clause 6 keeps with the maintainer.
