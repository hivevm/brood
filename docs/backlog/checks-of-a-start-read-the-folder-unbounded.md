# The checks of a start still read its folder without a bound

**Observed:** on 2026-12-24, in ticket 04 of patch 0.10.2. Since that ticket, a start, a clone into
a host folder, and a rebuild give their folder up at any read within one budget of 10 seconds. The
checks of the start do not: `home::refuse`, `host_access`, and `claude_data` resolve the source
folder and the Definition's mount sources by `claude::resolved`, outside the budget. They take the
host's environment, which crosses no thread, so bounding them needs the check split as the
Definition's read was split into `read_files` and `Files::resolve`. A folder that hangs only at
these reads still hangs the start.

**Where:** `Checking::check` and `reaches_clones` in `crates/brood-core/src/workspace.rs`, and
the calls of `claude::resolved` they make through `home.rs`, `host_access.rs`, and
`claude_data.rs` beside it; the budget is `Budget` in `crates/brood-core/src/bounded.rs`.

**Decided:** on 2026-12-24 the maintainer left it out of patch 0.10.2.

Drafted: 2026-12-24
