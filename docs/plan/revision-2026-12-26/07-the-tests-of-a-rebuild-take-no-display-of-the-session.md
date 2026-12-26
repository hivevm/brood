# Ticket: the tests of a rebuild take no display of the session that runs them

## What to build

Three unit tests of `crates/brood-core/src/rebuild.rs` pass or fail by the environment of the
session that runs them:

- `a_rebuild_without_options_keeps_each_choice_of_the_old_container` (about line 630);
- `the_display_carries_over_and_its_lack_is_named` (about line 1207);
- `the_display_an_image_names_is_no_display_of_the_old_container` (about line 1232).

Under a `DISPLAY` such as `:0` and a `WAYLAND_DISPLAY`, their start reads the host's display from
the process's environment and runs `xauth`, which the container lacks. It then names the display as
not applied, and the tests fail. With both variables unset they pass. A test that passes or fails
by the session's environment is a defect
([`AGENTS.md` §5](../../../AGENTS.md#5-quality-bar--definition-of-done)).

Their rebuild takes the host's environment from the test instead, as the tests of
`crates/brood-core/src/display.rs` give `of_host` an environment of their own (`host_with`), so
that a display is given or withheld by the test alone.

Evidence: the backlog entry of 2026-12-25 that this ticket replaces and deletes. The sessions of
one-place-per-concept ran their checks with `env -u DISPLAY -u WAYLAND_DISPLAY` for it, as the
hand-off of ticket 14 says, and so did the design revision of 2026-12-26. The maintainer chose it
as a ticket in that revision.

## Acceptance criteria

- [ ] Given a session whose environment holds `DISPLAY=:0` and `WAYLAND_DISPLAY`, when the tests
      of `brood-core` run, then the three tests pass.
- [ ] Given a session without either variable, when the tests run, then they pass as before.
- [ ] Given the three tests, when each asks for the host's display, then the display comes from
      the environment the test gives, never from the process's.

## Read first

- Touches: `crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/display.rs`
- SEC-host-display-for-workspace; the tests of `display.rs` (`host_with`) as the golden path

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the three tests, run once with both variables set and once without, decide the criteria;
- the scope is the tests of `rebuild` and at most a seam of `display`, and a wrong result costs
  one revert;
- it touches nothing the harness ADR keeps with the human (OPS-agents-work-tickets-in-parallel §6),
  and it is one ticket under its cap of two open at once (OPS-agents-work-tickets-in-parallel §5);
- a wrong result shows as one of the three failing under either environment; both runs green prove
  it right;
- the stop: where the seam needs a new parameter of a public function of `brood-core`, the session
  leaves its state here and hands off.
