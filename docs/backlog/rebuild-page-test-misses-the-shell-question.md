# The page test of the menu's rebuild missed the question of the login shell twice under load

**Observed:** on 2026-12-22, on the branch `feat/home-gh-git-2`, the page test
`the_menu_rebuilds_a_workspace_after_a_question_and_says_why_it_could_not` failed twice under
`scripts/check-all.sh`, each at its first wait: `asked.length === 1 && asked[0].includes('login
shell')` never held. The page showed the Workspace with its shell open, and the rebuild had been
answered with `409`. Alone, and in three runs of all API tests, it passed. The branch gave the
test's container the label `brood.git` later in the test; whether that bears on it is not known.

**Where:** `crates/brood-api/tests/page/mod.rs`, and the question the page asks after a rebuild
refused for its Sessions in `crates/brood-api/web/app.js`. The cause is unknown: the report of a
failed wait names no question asked. A first step is to name `asked` in that report. A flaky test
is a defect, not noise (AGENTS.md section 5).

Drafted: 2026-12-22
