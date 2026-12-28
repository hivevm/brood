# The display ADR names no rebuild among the cookie's removals

**Observed:** on 2026-12-27, in the review of PR #162.
[SEC-host-display-only-where-asked §3](../adr/SEC-host-display-only-where-asked.md) says that
`brood rm` removes the X11 cookie. The code removes it at a rebuild too, where the new container
gets no display (`create_new`). Since PR #162, the test
`a_rebuild_whose_new_container_gets_no_display_removes_the_old_cookie` decides that removal and
cites the ADR, but no clause writes the rule, and the *Enforcement* names no test of it. An
accepted ADR changes only by a supersession or a normalization.

**Where:** [SEC-host-display-only-where-asked §3](../adr/SEC-host-display-only-where-asked.md) and
its
*Enforcement*; `create_new` in `crates/brood-core/src/workspace.rs`.

Drafted: 2026-12-27
