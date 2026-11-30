# The template assumes one LICENSE file, which a dual license does not have

A finding about the template (NUC-template-learns-from-projects §1), for the next design revision
to draft.

- **Observed:** step 1 of `TEMPLATE-SETUP.md` of release v0.12.1 says to replace the text of
  `LICENSE` for another license. A dual license, here MIT OR Apache-2.0, ships as two files by the
  Rust convention, `LICENSE-MIT` and `LICENSE-APACHE`. The setup file's links to `LICENSE` broke,
  and the rule `docs/template-identity` reads only `LICENSE`, so it no longer checks the copyright
  holder.
- **Where:** step 1 of the setup file, the rule `docs/template-identity` of `scripts/check-docs.sh`,
  and the scaffold list of `scripts/test-template-setup.sh`.
- **Proposal for the template:** let step 1 name the dual-license case, and let the rule read every
  `LICENSE*` file at the top level.

Drafted: 2026-11-29
