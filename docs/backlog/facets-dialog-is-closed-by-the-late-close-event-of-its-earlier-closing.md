# facet's dialog is closed by the late close event of its earlier closing

**Observed:** on 2026-12-28, the page test
`the_dialog_to_remove_asks_about_claude_codes_data_and_keeps_it_at_first` failed 3 times in 40
runs on `main`, at the wait for the remove dialog of its second Workspace to open. A probe of the
page showed the dialog shown, then closed twice by facet's `h5-dialog` itself. Its handler of the
`close` event of its `<dialog>` closes it (`chunks/rr6wcmrm.js` of v0.1.0). That event came 1 to
17 ms after a closing, in 120 closings measured. A dialog shown again before the event of its
earlier closing comes is closed by that event. A user is not that fast, but a script that closes
a dialog and opens it again at once is.

**Where:** facet's `h5-dialog`; the test in `crates/brood-api/tests/page/mod.rs`, which now waits
for the event after the first closing and passed 60 runs of 60 so.

**Decided:** on 2026-12-28 the maintainer accepted the failures of the test as a backlog entry
for the merge of the facet branch; the cause above was found after.

**Left:** an issue for facet, drafted with the maintainer and posted once they approve it: a dialog
shown again ignores the `close` event of its earlier closing.

Drafted: 2026-12-28
