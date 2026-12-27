# The display's cookie is written by the process's environment

**Observed:** on 2026-12-27, in the review of PR #162. A rebuild without a display and a removal
forget the X11 cookie in the state folder of their caller's environment. `display::Reader::Host`
writes the cookie, and `display::Start::refresh` writes it again at a start, by the process's
environment instead. For the CLI and `brood serve` the two are the same. A test that starts a
Workspace with the host's display, with an environment of its own, would write a cookie into the
state folder of the user who runs the tests, where its removal does not look. No test was seen to
do so; it follows from the code.

**Where:** `Reader::read` and `Start::refresh` in `crates/brood-core/src/display.rs`;
[SEC-host-display-for-workspace §3](../adr/SEC-host-display-for-workspace.md).

Drafted: 2026-12-27
