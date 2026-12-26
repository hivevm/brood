# Forgetting the old display at a new container is not tested

**Observed:** on 2026-12-26, in the review of package E of one-place-per-concept. A rebuild whose
new container gets no display removes the X11 cookie of the old one by `display::forget`, in
`create_new`. Taking that call out fails no test, so a move of the steps of a creation could drop
it unseen.

**Where:** `create_new` in `crates/brood-core/src/workspace.rs`, `forget` in
`crates/brood-core/src/display.rs`; SEC-host-display-for-workspace §3.

**Decided:** not yet.

Drafted: 2026-12-26
