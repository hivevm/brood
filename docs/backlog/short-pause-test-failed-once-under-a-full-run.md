# The test of a line written across a short pause of the export failed again under a full run

**Observed:** on 2026-12-23, on the branch `feat/home-gh-git-3`, the API test
`no_line_written_across_a_short_pause_arrives_twice` failed once under a full
`cargo test --workspace` in the Dev Container; its message was not kept. The entry was dropped as
having no cause to act on, to be filed again on a new failure. On 2026-12-24, on the branch
`fix/0.10.1`, it failed again under a full `cargo test -p brood-api` in the Dev Container, in
`logged` of `crates/brood-api/tests/api.rs`: it asserted "the collector lacks …" after its 20
seconds. So a line did not arrive; none arrived twice. The next runs passed, and that branch
touches nothing the test runs. On 2026-12-24 again, on the branch `feat/patch-0.10.2`, its
neighbour `a_line_held_back_by_a_pause_arrives_once_a_second_pause_begins_before_it_is_read_again`
failed once under `scripts/check-all.sh`, as the collector lacked the line
`before-the-held-pause`, and passed three times alone; that branch touches nothing the test runs
either.

**Where:** `crates/brood-api/tests/api.rs`, the test and its helpers `exporting_logs`, `logged`,
`times_logged`, and the fake log's `handled`; the follower of a Workspace's log in
`crates/brood-api/src/telemetry.rs`, which keeps a place per stream so that a pause neither loses
nor doubles a line. A first step is to run the test in a loop under load, as a full run makes it,
and to keep which line was missing and when the export was turned on again. A flaky test is a
defect, not noise (AGENTS.md section 5).

Drafted: 2026-12-24
