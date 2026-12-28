# The folder reads ADR keeps a start's checks out of its budget

**Observed:** on 2026-12-27, noted while reviewing the release of 0.11.0. The *Out of scope* of
API-host-folder-reads-bounded still names "the reads of a start's checks, which resolve the
folder outside the budget".
[SEC-home-via-workspace-and-logins §2](../adr/SEC-home-via-workspace-and-logins.md) now makes
Brood read each host path of a start's checks within the start's budget, the budget of
[API-host-folder-reads-bounded §2](../adr/API-host-folder-reads-bounded.md), and the code does so.
The ADR's own clauses on the budget and the cap name the reads of a start, a rebuild, and a clone
into a host folder too
([API-host-folder-reads-bounded §3](../adr/API-host-folder-reads-bounded.md)). Its
*Out of scope* contradicts them and the later decision. The read of a build context stays outside
the budget, and that half of the item still holds. No behaviour is wrong; a reader of the ADR
alone is told the opposite of what Brood does.

**Where:** [API-host-folder-reads-bounded](../adr/API-host-folder-reads-bounded.md),
*Out of scope*;
[SEC-home-via-workspace-and-logins §2](../adr/SEC-home-via-workspace-and-logins.md).

Drafted: 2026-12-27
