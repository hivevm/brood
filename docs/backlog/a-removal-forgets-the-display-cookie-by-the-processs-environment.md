# A removal forgets the display's cookie by the process's environment

**Observed:** on 2026-12-27, in the review of PR #162. Since that PR, a rebuild whose new
container gets no display forgets the X11 cookie in the state folder of the plan's environment.
`workspace::remove` still forgets it by `display::forget`, which reads the process's environment,
and `display::Reader::Host` writes the cookie by that environment too. For the CLI and
`brood serve` the two environments are the same. A test is not: by reading, each API test that
removes `alpha` or `beta` through `DELETE /api/v1/workspaces/{name}` reaches `remove`, and so
deletes `~/.local/state/brood/display/alpha.xauth` or `beta.xauth` in the home of the user who
runs the tests. No such loss was seen; it follows from the code.

**Where:** `remove` in `crates/brood-core/src/workspace.rs`, `forget` and `Reader::read` in
`crates/brood-core/src/display.rs`, `workspace` in `crates/brood-core/src/removal.rs`;
[SEC-host-display-for-workspace §3](../adr/SEC-host-display-for-workspace.md).

Drafted: 2026-12-27
