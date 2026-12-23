# The page test of the menu's rebuild missed the question of the login shell twice under load

**Observed:** on 2026-12-22, on the branch `feat/home-gh-git-2`, the page test
`the_menu_rebuilds_a_workspace_after_a_question_and_says_why_it_could_not` failed twice under
`scripts/check-all.sh`, each at its first wait: `asked.length === 1 && asked[0].includes('login
shell')` never held. The page showed the Workspace with its shell open, and the rebuild had been
answered with `409`. Alone, and in three runs of all API tests, it passed. The branch gave the
test's container the label `brood.git` later in the test; whether that bears on it is not known.

**Where:** `crates/brood-api/tests/page/mod.rs`, and the question the page asks after a rebuild
refused for its Sessions in `crates/brood-api/web/app.js`. The report of the failed wait now names
`asked`. A `409` whose question lacks "login shell" means in this test that the listing of the
Sessions failed, since the page writes "(login shell)" for each listed shell. Two causes are known:

- The tests' `brood serve` gave the listing 1 second, against 10 seconds elsewhere. The fix of
  release 0.9.1 removed that bound, and the tests wait 10 seconds now.
- The connection to the Brood Server failed: `inspect`, the Exec Tunnel, or the connect of
  `connection_to` in `crates/brood-api/src/lib.rs`. No change touched that.

Neither was reproduced: this container has no Chromium, and three runs of all API tests under load
with the 1-second bound passed. Delete this entry once the test has passed under load in CI on ten
runs, or once a failure's `asked` names the cause. A flaky test is a defect, not noise (AGENTS.md
section 5).

Drafted: 2026-12-22
