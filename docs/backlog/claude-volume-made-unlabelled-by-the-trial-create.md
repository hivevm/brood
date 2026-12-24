# A rebuild's trial create may make the volume of Claude Code's data without its label

**Observed:** on 2026-12-24, in ticket 10 of the revision of 2026-12-23. A rebuild creates a trial
container with the new container's mounts before it removes the old one
([API-workspace-rebuilt-from-its-definition §4](../adr/API-workspace-rebuilt-from-its-definition.md)).
Where the new container gets the volume `brood-claude-<name>` and the old one had none, the trial
mounts that volume before Brood creates it with its label. The engine then makes the volume
itself, without the label, and `create_volume` takes it as it is. The next start of a new
container of that name refuses the volume as none of Brood's
([OPS-claude-data-kept-per-workspace §3](../adr/OPS-claude-data-kept-per-workspace.md)). The
volume of git's configuration is made before the trial for this reason
([SEC-git-config-in-a-volume §5](../adr/SEC-git-config-in-a-volume.md)).

**Where:** `create` in `crates/brood-core/src/workspace.rs`: the trial in the block `replace`, and
the `create_volume` of `plan.logins.claude_volume` after it.

Drafted: 2026-12-24
