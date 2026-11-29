# The template's setup self-test fails once step 6 is taken before the close

A finding about the template (NUC-template-learns-from-projects §1), for the next design revision
to draft.

- **Observed:** `scripts/test-template-setup.sh` of release v0.12.1 asserted that `--open` lists
  "step 6: … has no job" and "step 7: … names no golden path" on the repository itself. A project
  on the complex profile takes step 6 before the close, as `TEMPLATE-SETUP.md` asks, so the
  self-test, and with it `scripts/check-all.sh` and the job `docs`, turned red.
- **Where:** the case after "Steps 6 and 7: open on the scaffold" in the setup self-test.
- **Done here:** commit 4b1200d expects each line only while its step is still open on the tree.
- **Proposal for the template:** read the case from a fresh copy of the scaffold, or skip it once
  the README no longer carries the template's title.

Drafted: 2026-11-29
