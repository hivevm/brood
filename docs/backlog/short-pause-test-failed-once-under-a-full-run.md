# The test of a line written across a short pause of the export failed once under a full run

**Observed:** on 2026-12-23, on the branch `feat/home-gh-git-3`, the API test
`no_line_written_across_a_short_pause_arrives_twice` failed once under a full
`cargo test --workspace` in the Dev Container. Alone it passed three times, and it passed in the
next full run. That branch touched nothing the test runs. The message of the failure was not kept,
so it is not known whether a line arrived twice, the collector lacked a line after `logged`'s 20
seconds, or the setup failed.

**Where:** `crates/brood-api/tests/api.rs`, the test and its helpers `exporting_logs`, `logged`,
`times_logged`, and the fake log's `handled`; the follower of a Workspace's log in
`crates/brood-api/src/telemetry.rs`, which keeps a place per stream so that a pause neither loses
nor doubles a line (ticket 04 of the revision of 2026-12-22, PR #106). The test asserts that each
of four lines arrives once. A first step is to run it in a loop under load, as a full run makes
it, and to keep the times each line arrived. A flaky test is a defect, not noise (AGENTS.md
section 5).

Drafted: 2026-12-23
