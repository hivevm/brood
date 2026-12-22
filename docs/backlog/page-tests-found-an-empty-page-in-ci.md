# Four page tests found an empty page in CI once, for a cause not known

**Observed:** on 2026-12-21 the job `build` of the workflow Checks, run 50779593488, failed on
commit `b427e4d` of the branch `feat/telemetry-one-collector`. Four page tests waited in vain,
each with `shown: Ok(String(""))`: the page had not loaded within `WAIT`, 20 s. The API tests took
109 s in that run, about three times as long as otherwise. The same tests passed locally at that
commit and in CI before and after it. The log of the run is gone.

**Where:** `crates/brood-api/tests/page/mod.rs`. Since the ticket
`page-tests-find-empty-page`, a page test that waits in vain names what the page logged as an
error and each of its requests without an answer. Its clock starts only once the page has loaded.
The cause is unknown. Where the page stays empty in CI again, that output names it, and the cause
is recorded as an entry of its own. A flaky test is a defect, not noise (AGENTS.md section 5).

Drafted: 2026-12-22
