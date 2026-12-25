# Three tests of a rebuild take the display of the session that runs them

**Observed:** on 2026-12-25, in the design revision of the count since 2026-12-23. In a Dev
Container whose environment holds `DISPLAY=:0` and `WAYLAND_DISPLAY`, three unit tests of
`rebuild` failed on `main` as it stood (0d7b9f75), and passed with both variables unset:
`a_rebuild_without_options_keeps_each_choice_of_the_old_container`,
`the_display_carries_over_and_its_lack_is_named`, and
`the_display_an_image_names_is_no_display_of_the_old_container`. Their start read the host's
display from the process's environment, ran `xauth`, which the container lacks, and named the
display as not applied. A test that passes or fails by the session's environment is a defect
([`AGENTS.md` §5](../../AGENTS.md#5-quality-bar--definition-of-done)).

**Where:** the tests of `crates/brood-core/src/rebuild.rs`, about lines 574, 1143, and 1168, and
the read of the display in `crates/brood-core/src/display.rs`; SEC-host-display-for-workspace.
