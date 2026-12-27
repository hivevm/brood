# The collector ADR names no test of a log's resume

**Observed:** on 2026-12-27, in the review of PR #161. The *Enforcement* of
OPS-one-collector-shown-per-signal lists each test of a Workspace's log in
`crates/brood-api/tests/api.rs` by name. It names none for the resume of a stream that ends while
the container runs on, which
[OPS-one-collector-shown-per-signal §6](../adr/OPS-one-collector-shown-per-signal.md) decides. The
test that PR #161 adds, `a_line_kept_while_a_read_ended_before_its_first_line_arrives`, decides
that resume and cites the ADR, but the list does not carry it. That a log without a time goes on
as before holds by reading alone, since the fake engine's log always gives times. An accepted ADR
changes only by a supersession or a normalization, so PR #161 left the list as it reads.

**Where:** [OPS-one-collector-shown-per-signal](../adr/OPS-one-collector-shown-per-signal.md),
*Enforcement*; `crates/brood-api/tests/api.rs`; `follow_workspace` in
`crates/brood-api/src/telemetry.rs`.

Drafted: 2026-12-27
