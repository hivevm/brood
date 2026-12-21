# Ticket: page tests that find an empty page say why, and wait it out

## What to build

On 2026-12-21 the job `build` of the workflow Checks failed on commit `b427e4d` of the branch
`feat/telemetry-one-collector`. Four page tests waited in vain for the page:

- `a_start_refused_for_a_login_leads_to_the_section_that_gives_it`
- `a_refused_git_url_shows_what_it_reaches_of_the_host_and_checks_none_of_it`
- `an_ended_conversation_goes_on_and_a_running_one_goes_on_in_a_copy`
- `a_choice_is_a_menu_or_segments_of_the_page_and_sets_what_its_select_holds`

Each ended with `never true: …` and `shown: Ok(String(""))`. The body was empty, so the page
never loaded within `WAIT`, 20 s. The same tests passed in the completed runs at `48da798` and
`9310c83`. The cause is not known; the load of the parallel run is a guess.

A page test that waits in vain must say why: what the browser logged, and whether the page's own
requests were answered. Where the cause is the test's, such as a page opened before its server
answers, the test must wait for that and not for time. Where it is the product's, it becomes a
finding of its own.

## Acceptance criteria

- [ ] Given a page whose script throws as it loads, when a page test waits in vain, then its
      failure shows the browser's console error beside `never true:` and `shown:`.
- [ ] Given a page whose request to the API is not answered, when a page test waits in vain, then
      its failure names that request and its state.
- [ ] Given the cause of the empty page in the run of `b427e4d`, once found by the above or by
      reasoning, when the fix lands, then a test that recreates that cause fails without the fix
      and passes with it, or the hand-off says why no test can recreate it.

## Read first

- Touches: `crates/brood-api/tests/page/mod.rs`, `crates/brood-api/tests/api.rs` (`Served`)
- The failed run: `gh run view 50779593488 --log-failed`.
- AGENTS.md section 5: a flaky test is a defect, not noise; nobody retries it until green.

## Blocked by

- None (can start immediately)

## Mode

with the human: the cause is not known, and a fix may reach the product.
