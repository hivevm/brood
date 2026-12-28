# ARC-start-removal-steps-shared: The steps of a start and of a removal stand once, for the CLI and the API alike

- **Status:** 🟢 accepted
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, every command that starts, rebuilds, stops, or removes a Workspace or removes its data of Claude Code

## Context

`brood up` starts a Workspace from the CLI (G-5), and the start stream of the local API starts
one from the UI (G-36). `brood rebuild`, `brood stop`, and `brood rm` have their endpoints in the
API too (G-14, G-15, G-16). A start takes the same steps in both UIs:

- **Before the start:** it parses the logins and git's choice, reads the settings, takes what
  they give for the start, and calls the start of a new or existing container or a rebuild.
- **After the start:** once `brood-core` has created or started the Workspace, it places the Brood
  Server and opens its Exec Tunnel. It installs Claude Code where the Workspace lacks it
  ([OPS-programs-current-from-host-copies](OPS-programs-current-from-host-copies.md)). It runs
  the create commands, marks them done, and runs the start commands
  ([SEC-lifecycle-and-host-commands §3, §6](SEC-lifecycle-and-host-commands.md), G-11).

A removal chains the removal of the container, of git's volume, of the folder of Claude Code's
data, and of that folder's volume. `brood claude-data rm` and `DELETE /api/v1/claude-data/{name}`
remove a folder of data whose Workspace is gone, with its volume. Before a Workspace ends by a
stop, a rebuild, or a removal, each UI asks whether Sessions run, and refuses a paused Workspace.

A copy of these steps in each UI lets a change reach one and miss the other. The design revision
of the spec nuc-definitions found the steps after a start held twice, and they moved into one
module of `brood-api`, `after_start`. The steps before a start, those of a removal, and the guard
stayed with each caller. The architecture review of 2026-12-25 counted 74 commits that touch both
UIs' entry files. bf6426ff fixed one removal in both. 272b28cb, ea366b43, 1639d502, and f16b6eed
each landed a start option twice. The copies had drifted:

1. **Host ports.** The CLI took `--allow-host-ports`, and the API no such field, until
   [SEC-host-ports-allowed-per-start](SEC-host-ports-allowed-per-start.md).
2. **The logins and the shared logins.** The CLI refused `--logins host --share-logins` by clap's
   `conflicts_with`. The API accepted `"logins":"host","shareLogins":true` and refused only a
   contradiction, such as `"logins":"none","shareLogins":true`.
3. **The collector.** The API passed `brood serve --otlp`; the CLI passed none.
4. **The pin of a host command.** The API took `hostCommand`, the command a client was shown; the
   CLI took none.
5. **The install of Claude Code.** The API masked the install where it ran a program in place of
   `claude`, its test seam; the CLI did not.
6. **A failed removal of data.** The CLI failed with the core's bare error. The API answered 500
   with "the container of '…' is removed, its data of Claude Code not: …", and no body of what is
   gone.
7. **The file of the current Workspace.** The CLI read `XDG_STATE_HOME` and `HOME` from the
   process. The API read them through its env closure, as it reads every host path of the
   settings.

The steps before a start and of a removal need `brood-core` alone. The guard needs a list of
Sessions, which only `brood-client` gives. The steps after a start need both. `brood-core` must
not depend on `brood-client`, `brood-api` must not depend on `brood-cli`, and `brood-api` and
`brood-cli` depend on both ([ARC-crates-with-local-api §2](ARC-crates-with-local-api.md)).

The CLI is no client of the API: it links `brood-core` and `brood-client` itself.
[API-ui-through-local-http-api §1](API-ui-through-local-http-api.md) binds every other UI. So the
steps can stand once only in a crate both link: `brood-core`, `brood-client`, or `brood-api`.

## Decision

We will hold the steps before a start and of a removal, and the guard of running Sessions, once in
`brood-core`, and the steps after a start once in `after_start` of `brood-api`, for `brood-cli`
and `brood-api` alike.

1. **One place in brood-core.** `brood-core` must hold each of these steps once, in the module
   named:
   - `start_steps`: from what the caller asked, the settings, and the record of the old container
     of a rebuild, to the call of `workspace::start` or `rebuild::rebuild`;
   - `removal`: the removal of a Workspace with its container, git's volume, the folder of Claude
     Code's data, and that folder's volume. It also holds the removal of a folder of Claude Code's
     data whose Workspace is gone, with its volume, as `brood claude-data rm` does;
   - `ending`: the guard of running Sessions before a stop, a rebuild, or a removal.

   `brood-cli` and `brood-api` must not keep a copy of these steps.
2. **What stays with the caller.** The CLI and the API keep their parsing and their output:
   - the CLI parses its arguments, asks its questions on a terminal, and writes to its standard
     streams;
   - the API parses its JSON, checks that its folders are absolute, and answers with its statuses
     and bodies;
   - each UI words its own option to go on, such as `--force` or `force=true`, and adds it to the
     reason `ending` returns.

   The core functions take what a caller chose as their input. They return what became of each
   step.
3. **Through both crates.** A start runs through both crates:
   - each UI calls `start_steps` of `brood-core`, then `after_start` of `brood-api`;
   - `after_start` and `lifecycle` stay in `brood-api`, as clauses 7 and 9 decide;
   - the install of Claude Code after a start stays in `after_start`;
   - the crate graph of [ARC-crates-with-local-api §2](ARC-crates-with-local-api.md) stays.
4. **The guard.** `ending` must take a closure that lists the running Sessions of the Workspace.
   - `ending` must decide when a list is needed: for a running Workspace, without `force`.
   - `ending` must refuse a paused Workspace, and one whose Sessions cannot be listed, with the
     reason.
   - `ending` must return the Sessions it found, and the caller decides what to do with them.
   - The CLI must ask on a terminal and refuse elsewhere. The API must answer `409` with them.
5. **The parts stay inside.** These parts must be visible only inside `brood-core`:
   - `settings::Kept::start`, `workspace::start`, and `rebuild::rebuild`;
   - `workspace::remove` and `git_config::remove_after_workspace`;
   - `claude_data::remove_of`, `own_volume::Kind::remove`, and `claude_data::remove_kept`.

   A UI that copies a step then fails to compile.
6. **The drifts.** Each drift of the Context is settled so:
   1. **Host ports:** as
      [SEC-host-ports-allowed-per-start](SEC-host-ports-allowed-per-start.md) decides.
      `start_steps` must take the allowance of host ports from both UIs alike.
   2. **The logins:** `start_steps` must accept the shared logins together with the choice `host`.
      It must refuse the shared logins with any other choice, by one text of its own. The CLI must
      drop clap's `conflicts_with` between `--share-logins` and `--logins`. The shared logins mean
      `host`, as [SEC-logins-host-or-none-chosen §2](SEC-logins-host-or-none-chosen.md) says.
   3. **The collector:** `start_steps` must take the collector from its caller. `brood up` and
      `brood rebuild` must pass none. The API must pass the one of `brood serve --otlp`, as
      [OPS-one-collector-shown-per-signal §8](OPS-one-collector-shown-per-signal.md) prescribes.
   4. **The pin of a host command:** `start_steps` must take the pin from its caller. The CLI must
      pass none. The pin is the API's answer to a refusal of a host command: a client sends back
      the command it was shown.
   5. **The install of Claude Code:** the caller must choose it, as clause 8 says. The API must
      ask for no install where it runs a program in place of `claude`. That choice is the API's
      test seam, and it must stay.
   6. **A failed removal of data:** `removal` must return an error that carries what is gone: the
      Workspace, its container, and what became of git's volume. Its text is the API's of
      2026-12-26.
      - The CLI must exit non-zero with that text.
      - The API must answer `500` with that text as `error`, and its body must carry `removed`,
        `container`, and `gitVolume` beside it.
      - A fault of git's volume must not stop the removal, and `removal` must report it. The
        volume goes only after the container, as
        [SEC-git-config-in-a-volume §14](SEC-git-config-in-a-volume.md) says.
   7. **The file of the current Workspace:** `removal` must take the env closure and find the file
      through it. The CLI must pass the process's env.
7. **One place after a start.** The module `after_start` of `brood-api` must take these steps:
   - place the Brood Server and open its Exec Tunnel;
   - install Claude Code where the caller asks for it;
   - run the create commands, set their marker, and run the start commands.

   `brood-cli` and the API's start stream must not keep a copy of these steps.
8. **What differs after a start stays with the caller.** The caller chooses whether Claude Code is
   installed. The caller chooses how a phase and the keys `placing` and `installing-claude` reach
   its user:
   - `brood up` writes them to standard error;
   - the API sends them as messages of the start stream.

   The module returns the open connection to the Brood Server and what became of Claude Code.
9. **The lifecycle runner.** The module `lifecycle`, which runs the commands through that
   connection, must stay private to `brood-api`. Callers reach it only through `after_start`.

**Out of scope:**

- the forwards a start leaves to `brood forward` and `brood serve`;
- a crate of its own for the steps, which clause 5 of
  [ARC-crates-with-local-api](ARC-crates-with-local-api.md) would have to admit;
- how `workspace::start` and `rebuild::rebuild` are cut inside, and the module of a start's
  phases;
- the exact words of each refusal, besides that each stands once in `brood-core`.

## Latitude

None.

## Alternatives considered

- **The steps after a start in `brood-core` too** — they need `brood-client` for the Brood
  Server's connection, and `brood-core` must not depend on it
  ([ARC-crates-with-local-api §2](ARC-crates-with-local-api.md)). The move would change the crate
  graph for steps that stand once already.
- **A crate of its own for the steps after a start, below `brood-api` and `brood-cli`** — the
  steps would sit apart from the HTTP code. It needs an ADR that changes the crate graph of
  [ARC-crates-with-local-api](ARC-crates-with-local-api.md), for one module of some sixty lines.
- **A module on the library side of `brood-cli`** — `brood-api` must not depend on `brood-cli`
  ([ARC-crates-with-local-api §2](ARC-crates-with-local-api.md)).
- **One function `brood_api::start` that composes `start_steps` and `after_start`** — the CLI and
  the API would make one call instead of two. Yet a rebuild finds its Workspace and runs the guard
  first. Between the two calls, each UI turns its own phases and notices into output. The function
  would take every closure of both, and save one line per UI.
- **All of it in `brood-api`** — the CLI calls `brood-api` already for `after_start`. Yet the
  steps before a start and a removal need no HTTP and no `brood-client`. In `brood-core` they are
  tested with the fake Backend, beside the functions they call.
- **The guard in `brood-client`** — it lists the Sessions there already. Yet it would need
  `workspace::Workspace` of `brood-core`, and `brood-client` must not depend on it.
- **A copy of the steps in each caller** — each change to the steps lands twice, and a fix to one
  copy can miss the other. The drifts of the Context show it.
- **Keep the copies, and a test that compares them** — a test can compare what the copies do for
  the options it knows. A new option lands in one copy and in no test.
- **The CLI as a client of the API** — one place by construction. Yet `brood up` would need a
  running `brood serve`, and every command would cross HTTP.

## Sources / Prior art

- The design revision of the spec nuc-definitions, which found the steps after a start held
  twice, once in `brood up` and once in the API's start stream.
- The architecture review of 2026-12-25, which counted the commits named in the Context.
- The research of 2026-12-26 on the plan one-place-per-concept, which found the drifts of the
  Context in `crates/brood-cli/src/main.rs` and `crates/brood-api/src/lib.rs`.
- Rust's visibility `pub(crate)`, [The Rust Reference, Visibility and
  privacy](https://doc.rust-lang.org/reference/visibility-and-privacy.html), which lets the
  compiler refuse a call of a part from another crate.

## Consequences

- Positive: an option of a start, a step after it, and a step of a removal land once and reach
  both UIs.
- Positive: each drift has one answer, and a test of `brood-core` holds it.
- Positive: the compiler refuses a UI that calls a part of the steps on its own.
- Negative / trade-offs: a start crosses two crates, `start_steps` in `brood-core` and
  `after_start` in `brood-api`. Each UI keeps the two calls in order.
- Negative / trade-offs: `brood up` calls into the crate of the local API, though it serves no
  HTTP. The module's name says that it serves both.
- Negative / trade-offs: `brood up` reports `placing` on standard error, as the API's start
  stream does.
- Negative / trade-offs: `brood up --logins host --share-logins` starts where it was refused.
- Negative / trade-offs: `brood rm` whose data cannot be removed says what is gone in the API's
  words, not the core's bare error.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- The structural test `crates/brood-cli/tests/steps_in_core.rs` reads the sources of `brood-cli`
  and `brood-api`. It fails where either names a part of clause 5. So each UI is seen to call the
  modules of clause 1.
- The unit tests of `crates/brood-core/src/start_steps.rs` and
  `crates/brood-core/src/removal.rs` run with the fake Backend and check each drift of clause 6:
  - the shared logins with `host` start, and with `none` are refused by the one text;
  - the collector, the pin, the allowance of host ports, and the choice of Claude Code's install
    reach the start as the caller gave them;
  - a removal whose data cannot be removed returns what is gone, after git's volume;
  - the file of the current Workspace follows the env closure.
- The unit tests of `crates/brood-core/src/ending.rs` check a Workspace that does not run, a
  paused one, one whose Sessions cannot be listed, one with Sessions, and `force`.
- `a_paused_workspace_is_neither_stopped_nor_rebuilt_nor_removed_without_force`, in
  `crates/brood-cli/tests/claude.rs`, and
  `a_stop_refuses_while_sessions_run_or_cannot_be_listed_and_keeps_the_container`, in
  `crates/brood-api/tests/api.rs`, check a paused Workspace. Each answers with the reason `ending`
  returns.
- `each_option_of_a_start_reaches_start_steps_alike_from_the_cli_and_the_api` and
  `the_shared_logins_are_taken_beside_the_choice_host_as_the_api_takes_them`, in
  `crates/brood-cli/src/main.rs`, give each option of a start to the CLI's parser and to the API's
  parser. They check that both hand the same input to `start_steps`.
- `a_removal_whose_data_cannot_be_removed_answers_500_with_what_is_gone`, in
  `crates/brood-api/tests/api.rs`, checks the answer `500` with its `removed`, `container`, and
  `gitVolume`.
- `a_start_asks_for_no_install_of_claude_code_where_the_api_runs_another_program`, in
  `crates/brood-api/tests/api.rs`, checks the API's test seam of clause 6.5.
- `a_removal_whose_data_cannot_be_removed_ends_non_zero_and_says_what_is_gone`, in
  `crates/brood-cli/tests/claude.rs`, checks that `brood rm` ends non-zero with the text that
  `removal` returns.
- `the_folder_and_the_name_a_start_records_are_those_named_gives_per_source`,
  `each_start_says_and_calls_the_engine_in_one_order_per_source`, and
  `a_start_whose_claude_data_is_refused_says_first_what_the_definition_asks_unacted`, in
  `crates/brood-core/src/workspace.rs`, check the order of a start's steps.

**Not mechanically decidable:** clauses 7 to 9. A copy of the steps after a start written again in
a caller compiles and passes every test. The reviewer must check that `brood-cli` and the API's
start stream call `after_start`, and that neither opens an Exec Tunnel of its own for a start.
