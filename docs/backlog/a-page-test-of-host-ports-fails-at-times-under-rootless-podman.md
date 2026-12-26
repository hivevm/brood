# A page test of host ports fails at times under rootless Podman

**Observed:** on 2026-12-26, in CI run 51959720499 of #143, job `podman (rootless)`. The page test
`a_git_urls_host_ports_are_shown_with_one_button_at_a_new_start_and_at_start` failed at a wait of
the page that never came true (`crates/brood-api/tests/page/mod.rs:289`). Its report named three
errors of the browser: the page asked the Workspace `ports` for its file `.git/config`, for its
folder `.git`, and for a terminal, and the API answered 409 to each. The tree had passed the same
job hours before, in run 51956611224, and the rerun of the job passed. So the failure depends on
timing: the page likely asks a Workspace that is not running yet, and a slower engine makes that
more likely.

**Where:** the test in `crates/brood-api/tests/page/mod.rs`, around line 1112, and the page's
asks for a Workspace's files and terminal in `crates/brood-api/web/app.js`.

**Decided:** not yet. Take it up when the test fails again, or with the next change to the page's
host ports: find which ask comes before the start, and either make the page wait for the
Workspace to run or let the test await the start before it reads the page's errors.

Drafted: 2026-12-26
