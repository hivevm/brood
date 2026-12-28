# The page test of the remove dialog fails at times

**Observed:** on 2026-12-28, on the branch `feat/facet-design-system`, in local runs of the whole
API suite. The page test `the_dialog_to_remove_asks_about_claude_codes_data_and_keeps_it_at_first`
failed twice in about ten runs while the Workspace's menu moved to facet's `h5-menu`. A wait for
the title to name the Workspace chosen, before its menu opens, followed in the same branch. It
failed once more in about seven runs as the details pane moved to facet, at a wait of the page
(`crates/brood-api/tests/page/mod.rs:290`) with no error of the browser; the output of that run
was not kept. It passed in the eight runs of the page tests that followed, and alone in each run.
A list item redrawn under the click that chooses a Workspace is the likely cause, not shown.

**Where:** the test in `crates/brood-api/tests/page/mod.rs`; the list of the Workspaces, built
anew in `render` in `crates/brood-api/web/app.js`, and the Workspace's menu, `h5-menu`.

**Decided:** on 2026-12-28 the maintainer accepted it as this entry for the merge of the facet
branch. Take it up when the test fails again: keep its output, find the wait that did not come true,
and either wait for what the page shows or keep the list item under a click.

Drafted: 2026-12-28
