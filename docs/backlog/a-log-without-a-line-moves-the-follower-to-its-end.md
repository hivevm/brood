# The follower of a log that gave no timed line goes on from the end of its read

**Observed:** on 2026-12-25, in the ticket of the flaky tests of the collector. Where the engine
gave no line with its time yet, the follower of a Workspace's log goes on from the second it saw
the stream end, by `now()`. A line the engine kept in the second before, after the read was
opened, is not given again and is never sent. The fake engine of the API tests showed it: a log
that ended at once, before its first line. No real engine was seen to end the stream of a running
container before its first line, so it was not changed there.

**Where:** `follow_workspace`, where `at.timed` is false, and `Stopped::after` in
`crates/brood-api/src/telemetry.rs`; OPS-one-collector-shown-per-signal §3 and §6.

Drafted: 2026-12-25
