# A login's folder may meet Brood's own folders

**Observed:** on 2026-12-26, in the second review of ticket 13 of one-place-per-concept. A
login's folder passes as Brood's own mount wherever its variable points. Under `--logins host:gh`,
a `GH_CONFIG_DIR` in another Workspace's folder of Claude Code's data passes, since its
`hosts.yml` is in `Held.brood_mounts`. With `claude.dataFolder` set elsewhere, a
`CLAUDE_CONFIG_DIR` in the default data folder passes too, as the base of Claude Code's folder.
The check before the create lets both pass by clause 4.

**Where:** `Held::of` and `Held::refused` in `crates/brood-core/src/home.rs`, `claude::apply` in
`crates/brood-core/src/claude.rs`; SEC-host-paths-as-kernel-resolves §4.

**Decided:** on 2026-12-26 the maintainer accepted it, since the variable is the host user's own
choice, and SEC-host-paths-as-kernel-resolves §4 stays as it reads. A later rule would refuse, at
the plan, a login's folder that meets any of Brood's own folders. The data folder under any
setting counts among them.

Drafted: 2026-12-26
