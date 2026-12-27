# The telemetry ADR claims every setting `claude.*`

**Observed:** on 2026-12-27, in the normalization of PR #156.
[OPS-one-collector-shown-per-signal](../adr/OPS-one-collector-shown-per-signal.md) names "the
settings `claude.*`" in its *Applies to* and in its clauses 2, 8, and 10, and says they hold for the
next container alone. The key `claude.dataFolder` of
[API-settings-file-with-program-keys §2](../adr/API-settings-file-with-program-keys.md) falls under
that name, though the telemetry ADR does not decide it. API-settings-file-with-program-keys reads
the telemetry keys as `claude.telemetry*`.

**Where:** the header and clauses 2, 8, and 10 of OPS-one-collector-shown-per-signal, and the clause
above.

Drafted: 2026-12-27
