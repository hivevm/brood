# The chat's rule of one writer names a reason from before per-Workspace data

**Observed:** on 2026-12-27, in the normalization of PR #156.
[API-chat-holds-one-open-claude §10](../adr/API-chat-holds-one-open-claude.md) says that an `ended`
conversation "may run in another container that shares the login", and so the web UI warns before
the first prompt and offers a copy. Since
[OPS-claude-data-kept-per-workspace §5](../adr/OPS-claude-data-kept-per-workspace.md) and
[OPS-claude-data-kept-per-workspace §8](../adr/OPS-claude-data-kept-per-workspace.md), each
Workspace keeps its own `projects/` and `sessions/`, so no other container writes its transcripts.
The rule may still hold for another process in the same container; its reason reads as before.

**Where:** the three clauses above.

Drafted: 2026-12-27
