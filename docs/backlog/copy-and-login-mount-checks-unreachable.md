# The checks of a copy of Claude Code and of a login's mount are reached by no source

**Observed:** on 2026-12-22, ticket 03 of home-gh-git put the home's check before the logins'
(SEC-home-mounted-by-named-folders §1). Since then, `refuse_copy` in
`crates/brood-core/src/claude.rs` and the mounts that `refuse_ways` judges are reached by no
source that the home and Brood's own folders do not refuse first. No test shows the refusal "copy
of Claude Code" any more.

**Where:** `refuse_copy` in `crates/brood-core/src/claude.rs`, and the mount half of
`refuse_ways`. They go, or stay as a second guard, by the maintainer's decision. The way that
`refuse_ways` names for the settings folder still reads "brood's settings and login profiles",
though Brood keeps no profiles: it changes with that decision.

Drafted: 2026-12-22
