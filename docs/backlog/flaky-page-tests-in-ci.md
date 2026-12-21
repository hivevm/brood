# Four page tests found an empty page in one CI run

**Observed:** on 2026-12-21 the job `build` of the workflow Checks failed on commit `b427e4d` of
the branch `feat/telemetry-one-collector`. Four page tests waited in vain for the page:

- `a_start_refused_for_a_login_leads_to_the_section_that_gives_it`
- `a_refused_git_url_shows_what_it_reaches_of_the_host_and_checks_none_of_it`
- `an_ended_conversation_goes_on_and_a_running_one_goes_on_in_a_copy`
- `a_choice_is_a_menu_or_segments_of_the_page_and_sets_what_its_select_holds`

Each ended with `never true: …` and `shown: Ok(String(""))`: the body of the page was empty, so
the page never loaded within the wait. The same tests passed locally at that commit, and in CI at
the commits before and after it, `48da798` and `9310c83`. The run took 109 s for the API tests.

**Where:** `crates/brood-api/tests/page/mod.rs`, the helper `until` and its wait `WAIT`, as the
job `build` of `.github/workflows/checks.yml` runs the tests in parallel. The cause is not known;
the load of a parallel run is a guess. A test that fails without a change is a defect of the suite,
not noise (AGENTS.md section 5).
