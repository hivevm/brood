# A withheld login of Claude Code is a subfolder in one ADR and a volume in another

**Observed:** on 2026-12-27, in the normalization of PR #156, and already at its base.
[SEC-host-paths-as-kernel-resolves §4](../adr/SEC-host-paths-as-kernel-resolves.md) lists among
Brood's own mounts "the subfolder `config` of the Workspace's data folder" where the login of Claude
Code is withheld.
[OPS-claude-data-kept-per-workspace §8](../adr/OPS-claude-data-kept-per-workspace.md) mounts the
volume `brood-claude-<name>` there and nothing of the Workspace's folder; the subfolder was given up
on 2026-12-23. A normalization changes no decision, so both stayed.

**Where:** the two clauses above.

Drafted: 2026-12-27
