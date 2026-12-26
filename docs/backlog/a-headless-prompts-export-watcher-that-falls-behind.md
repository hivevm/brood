# The export of a headless prompt reads the kept output again after its watcher falls behind

**Observed:** on 2026-12-26, in the review of ticket 15 of one-place-per-concept. A prompt
through the API is now exported by a watcher of its Session, not by the endpoint that reads it.
A watcher that reads slower than the Session writes loses its attach
(API-sessions-resume-where-stopped §4). The export's claim then drops. The next look for
Sessions reads the kept output again from its start: lines reach the collector twice, and past
1 MiB of output the first bytes are missing. A chat Session's export carried the same risk
before.

**Where:** `export_session` and `follow_sessions` in `crates/brood-api/src/telemetry.rs`, the
headless prompt in `crates/brood-api/src/lib.rs`; OPS-one-collector-shown-per-signal §6.

**Decided:** on 2026-12-26 the maintainer accepted the risk, and
OPS-one-collector-shown-per-signal §6 stays as it reads. Take it up when a lost export watcher
is seen, or with a measure of how often one falls behind.

Drafted: 2026-12-26
