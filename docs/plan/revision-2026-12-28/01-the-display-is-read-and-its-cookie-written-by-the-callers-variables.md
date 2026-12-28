# Ticket: the display is read, and its cookie written, by the caller's variables

## What to build

A start and a rebuild in `brood-core` take the host's variables from their caller, as the env
closure that `start_steps`, `removal`, and `rebuild` are handed. The display is the one part that
still reads the process's environment instead. `display::Reader::Host` reads `DISPLAY`,
`WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR`, and the state folder of the X11 cookie by
`std::env::var`. `display::Start::refresh` writes the cookie again at a start by the same
environment. Since #164, a removal and a rebuild forget the cookie in the state folder of the
caller's variables. So a caller whose variables differ from the process's, as a test's do, writes
the cookie in one folder and forgets it in another.

The concept "the host's variables" is in two places, and it cost two fixes of the same kind:

- #162 moved the rebuild's forgetting of the cookie to the plan's variables, after a test of a
  rebuild had removed a cookie in the developer's own home. It took two rounds of review.
- #164 moved the removal's forgetting the same way, for the same reason, after the review of #162
  named it under *Found*. It took two rounds of review too.

Make the display read by the variables of the caller: `Reader::Host` reads the env closure of the
start or rebuild that holds it, and `Start::refresh` writes by it. Add a structural test that
refuses a read of the process's environment in `brood-core` outside a list of named exceptions,
such as `docker.rs` for `DOCKER_HOST`, `opener.rs` for `BROWSER`, and `workspace::current_file`,
which only the CLI calls. Three more reads stand today and need a decision: `place::servers` reads
`BROOD_SERVER_DIR`, two tests of `features.rs` read `PATH`, and a test of `paths.rs` holds
`std::env::var_os(` inside a string, which a check of the text alone flags. Where an exception is
not obvious, the session asks.

This ticket takes up the backlog entry
`the-display-cookie-is-written-by-the-processs-environment.md`, which the commit that filed this
ticket deleted.

## Acceptance criteria

- [ ] Given a start with the host's display whose env closure names a state folder of its own,
      when it writes the X11 cookie, then the cookie stands in that folder and none in the
      process's.
- [ ] Given a container with the display whose cookie file stands in the caller's state folder,
      when it starts again, then `refresh` writes the cookie there.
- [ ] Given a source file of `brood-core` that reads `std::env::var` or `std::env::var_os` outside
      the named exceptions, when the tests run, then the structural test fails and names the file
      and line.
- [ ] Given the CLI and `brood serve`, whose env closure is the process's environment, when they
      start, rebuild, or remove a Workspace with the display, then the cookie stands and goes in
      `$XDG_STATE_HOME/brood/display/<name>.xauth`, as before.

## Read first

- Touches: `crates/brood-core/src/display.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/start_steps.rs`
- SEC-host-display-for-workspace §3, SEC-host-paths-as-kernel-resolves §2
- The hand-offs of #162 and #164, for the tests of the cookie's removal
- The structural test of `xdg` in `crates/brood-core/src/paths.rs`, the pattern of a source check
  in `brood-core`

## Blocked by

- None (can start immediately)

## Mode

with the human: the X11 cookie is a credential mounted into a Workspace, which
OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer. The list of exceptions of the
structural test is the human's call too.
