# Comment lines of code are not held to 100 columns

**Observed:** on 2026-12-26, when Brood took up NUC v0.16.0 with nuc 0.14.0. nuc 0.14.0 adds the
rule `comments/width`, which holds a comment line of code to 100 columns
(`[comments/width:wide]`). It runs only where `rules` of `nuc.toml` names it. Turned on in a trial,
it reported 48 lines in 24 files.

**Where:** `nuc.toml`, and line 99 of the template's `.agents/skills/work-tickets/test-claim.sh`,
which Brood does not edit.

**Decided:** on 2026-12-26 the maintainer chose to keep the rule off in the take-up of v0.16.0
and to rewrap Brood's own 47 lines in a pull request of its own; that pull request did so. The
rule stays off until a template release fixes the line of its script; v0.16.0 still ships it at
101 columns. The take-up of that release turns the rule on.

Drafted: 2026-12-26
