# Comment lines of code are not held to 100 columns

**Observed:** on 2026-12-26, when Brood took up NUC v0.16.0 with nuc 0.14.0. nuc 0.14.0 adds the
rule `comments/width`, which holds a comment line of code to 100 columns
(`[comments/width:wide]`). It runs only where `rules` of `nuc.toml` names it. Turned on in a trial,
it reported 48 lines in 24 files.

**Where:** `nuc.toml`; most of the 48 lines are under `crates/`: `brood-core/src/workspace.rs` and
`brood-api/web/app.js` with 8 each, `brood-cli/src/main.rs` with 4, `brood-core/src/rebuild.rs`
and `brood-cli/src/session.rs` with 3 each, and 1 or 2 in each of 17 more files. One is in
`scripts/build-release.sh`. One is in the template's `.agents/skills/work-tickets/test-claim.sh`,
which Brood does not edit.

**Decided:** on 2026-12-26 the maintainer chose to keep the rule off in the take-up of v0.16.0
and to turn it on in a pull request of its own, which rewraps the 47 lines of Brood's own. The
line of the template's script needs a fix in the template, or the rule waits for it.

Drafted: 2026-12-26
