# The ADR of the host's IDs keeps an Out-of-scope item on the ruleset

**Observed:** on 2026-12-27, in the normalization of PR #156. The split of the old ADR of the host's
IDs moved the measure of the engines, with the required checks, to
[OPS-engine-checks-gate-each-engine](../adr/OPS-engine-checks-gate-each-engine.md). Both
[ARC-host-ids-for-remote-user](../adr/ARC-host-ids-for-remote-user.md) and that ADR now list "the
settings of the ruleset on `main`" as out of scope. In ARC-host-ids-for-remote-user nothing is left
that the item marks off. A normalization carries every Out-of-scope item, so it stayed.

**Where:** the *Out of scope* of both ADRs.

Drafted: 2026-12-27
