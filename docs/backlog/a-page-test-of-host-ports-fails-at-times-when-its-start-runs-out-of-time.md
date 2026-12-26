# A page test of host ports fails at times when its start runs out of time

**Observed:** on 2026-12-26, in attempt 1 of CI run 51959720499 of #143, job `podman (rootless)`.
The page test `a_git_urls_host_ports_are_shown_with_one_button_at_a_new_start_and_at_start` failed
at its first wait for the question of host ports (`crates/brood-api/tests/page/mod.rs:289`). The
page showed the new start of `ports` as failed: its folder under `/tmp` "did not answer within 10
seconds". So the reads of the start's folder ran out of the start's budget, and the question never
came. The three errors of the browser follow from that. The page looked at the Workspace, which was
not running, and the API answered 409 to its reads of `.git/config` and `.git` and to its terminal.
The test runs against the fake engine, not Podman. The same tree had passed the same job half an
hour before, in run 51956611224, and attempt 2 passed. Why a read of a local folder took that long
was not found; a loaded runner is the likely cause.

**Where:** the test in `crates/brood-api/tests/page/mod.rs`, around line 1112; `PATIENCE` and
`Budget` in `crates/brood-core/src/bounded.rs`, which the reads of a start's folder share;
`loadRepository` in `crates/brood-api/web/app.js` for the 409s.

**Decided:** not yet. Take it up when the test fails again: find which read of the start's folder
took the time, and then either give the page tests' starts a budget of their own or find what held
the read.

Drafted: 2026-12-26
