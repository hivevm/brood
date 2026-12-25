# The test of what brood serve sends to the collector failed once under a pre-push run

**Observed:** on 2026-12-25, on the branch `chore/release-0.10.1`, the API test
`serve_sends_its_spans_the_metrics_and_the_logs_of_its_workspaces_to_the_collector` failed once
under the pre-push hook's `cargo test --workspace --locked` in the Dev Container. The run printed
`{"error":"the Brood Server refused the call: no process Session 3 in this server"}` beside the
failure; which assertion failed was not kept. The test passed five times alone and the whole
`brood-api` API suite passed three times right after, and the hook's second run passed. The branch
changed only the version, in `Cargo.toml`, `Cargo.lock`, `docs/API.md`, and `docs/HANDBOOK.md`.

**Where:** `crates/brood-api/tests/api.rs`, the test, which starts three process Sessions: one by
its own client, one through `POST /api/v1/workspaces/alpha/claude`, and a detached one that "ends
long before the next look for Sessions, so only its own watcher sends it"; the watcher of a
Session's output in `crates/brood-api/src/telemetry.rs`; the refusal itself in
`crates/brood-server/src/process.rs`. Session 3 is likely the detached one, the third the test
starts. The refusal is the one an attach gets for a Session the Brood Server no longer holds. It may
have come from the watcher, which asked for a Session that had ended and was gone, a race between a
Session's end and the look for Sessions. It may as well have come from the test's own attach to the
detached Session's output near its end. Neither is confirmed. A first step is to run the test in a
loop under load, as a full run makes it, and to keep the whole output of a failure. A flaky test is
a defect, not noise (AGENTS.md section 5).
