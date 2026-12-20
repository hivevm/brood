# A test of the API on stopping a Workspace fails at times

- **Observed:** on 2026-12-20, one of five runs of all tests of `brood-api` failed, on a host with
  16 CPUs. The test alone passed six times of six. With one tunnel failure set, the answer to a stop
  listed the Session that runs. The test expects an empty list, since the Brood Server is not
  reached.
- **Where:** `crates/brood-api/tests/api.rs`, in
  `a_stop_refuses_while_sessions_run_or_cannot_be_listed_and_keeps_the_container`, the case
  "Nor one whose Brood Server cannot be reached".
- **Not known:** the cause. A guess is that another call of the server takes the one failure that
  the test sets, before the stop does.
