# Ticket: the structural tests read the sources through one module

## What to build

Nine tests decide a rule by reading Brood's own sources as text. In `brood-core`, three share
the module `source_files` of `paths.rs`, its walker `sources` and its cut `before_tests`; the
others walk and split the text in their own way:

- `crates/brood-core/src/paths.rs`, `no_other_source_tests_a_variable_for_a_folder` and
  `no_other_module_resolves_a_host_path`, by `source_files`; the first also cuts a function's
  body by `body_of`;
- `crates/brood-core/src/mount_rules.rs`, `no_other_module_calls_a_rule_of_a_mount_from_the_host`,
  by the same `source_files`;
- `crates/brood-core/src/labels.rs`, `no_other_module_names_a_labels_key`;
- `crates/brood-core/src/own_volume.rs`, `no_other_module_makes_a_volume_of_a_workspace_s_own`;
- `crates/brood-cli/tests/steps_in_core.rs`, with a second copy of the same `sources`;
- `crates/brood-cli/tests/unique_names.rs`, with `engine_tests` and its own search for the
  function a line stands in;
- `crates/brood-api/tests/wait/check.rs`, with `sources` and `function_of`;
- `crates/brood-api/tests/page/navigation.rs`, `no_page_test_navigates_from_a_script_it_evaluates`.

The logic is written a second time across the crates, and in `brood-core` by `labels.rs` and
`own_volume.rs` beside `source_files`. The reviews found its gaps twice since 2026-12-25:

- the review of #155 had `wait::check` miss `time::sleep(` and a `use` of a sleep, and exempt a
  fake's delay by its name in any file (should-fix, fixed in 8eb60096);
- the review of #154 asked for a self-test of the text check of `xdg` (should-fix, fixed in
  c433d45d). Its hand-off names a gap left: a value bound to a local and tested in a later
  statement passes it.

Give the structural tests one module that lists the `.rs` files under a folder, skips comment
lines, and names the function a line stands in, with a self-test of its own. Move each of the
nine onto it where its rule allows, and keep what each rule decides unchanged. Where the module
lives across crates is the human's call. One precedent is `crates/brood-cli/tests/unique/mod.rs`,
which the tests of `brood-api` include by `#[path]`. Another is a test module in `brood-core`
alone, where three tests share one walker already.

## Acceptance criteria

- [ ] Given the module, when its self-test runs, then it finds a nested `.rs` file, skips a
      comment line and a `fn ` inside a string, and names the function of a line in a nested
      block.
- [ ] Given each of the nine tests, when it is moved, then it is seen to fail with its rule
      broken as before, and passes on the tree.
- [ ] Given the tree after the change, when it is searched, then no test outside the module
      walks a folder of sources with `read_dir` itself, except those the human keeps, each named
      in the hand-off with its reason.

## Read first

- Touches: `crates/brood-core/src/paths.rs`, `crates/brood-core/src/mount_rules.rs`,
  `crates/brood-core/src/labels.rs`, `crates/brood-core/src/own_volume.rs`,
  `crates/brood-cli/tests/steps_in_core.rs`, `crates/brood-cli/tests/unique_names.rs`,
  `crates/brood-api/tests/wait/check.rs`, `crates/brood-api/tests/page/navigation.rs`
- ARC-crates-with-local-api, for where a module shared by the tests of several crates may stand
- `docs/CONVENTIONS.md`, *A test of a failure reaches the branch it names*

## Blocked by

- None (can start immediately)

## Mode

with the human: the place of a module shared by the tests of three crates is a choice of
structure, and the maintainer chose a helper per crate before keeping the one `#[path]` include of
#155.
