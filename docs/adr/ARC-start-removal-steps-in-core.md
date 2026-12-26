# ARC-start-removal-steps-in-core: The steps before a start, the steps of a removal, and the guard of running Sessions live once in brood-core, which the CLI and the API both call

- **Status:** 🟡 proposed
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, every command that starts, rebuilds, stops, or removes a Workspace or removes its data of Claude Code

## Context

[ARC-start-steps-in-one-place](ARC-start-steps-in-one-place.md) keeps the steps *after* a start
in one module of `brood-api`, `after_start`. It leaves the steps before a start, and those of a
removal, to each caller. So `brood-cli` and `brood-api` each hold a copy of them:

- **Before a start.** `StartOptions::asked`, `up`, and `rebuild` of the CLI, and
  `run_start_steps` of the API, each parse the logins and git's choice, read the settings by
  `settings::Kept::read`, take `settings::Kept::start`, build `Wanted`, and choose between
  `workspace::start` and `rebuild::rebuild`.
- **A removal.** `rm` of the CLI and `remove` of the API each chain `workspace::remove`, the
  removal of git's volume (`git_config::remove_after_workspace`), the folder of Claude Code's data
  (`claude_data::remove_of`), and its volume (`claude_data::remove_own_volume`). `brood
  claude-data rm` and `DELETE /api/v1/claude-data/{name}` each chain `claude_data::remove_kept`
  and the removal of the volume.
- **The guard.** Before a Workspace ends by a stop, a rebuild, or a removal, `agreed` of the CLI
  and `may_end` of the API each ask whether Sessions run. Each lists them through
  `brood_client::running_sessions`, and each refuses a paused Workspace.

Each UI calls each of these parts once today; only the CLI calls `settings::Kept::start` twice, in
`up` and in `rebuild`. The architecture review of
2026-12-25 counted 74 commits that touch both UIs' entry files. bf6426ff fixed one removal in
both. 272b28cb, ea366b43, 1639d502, and f16b6eed each landed a start option twice. The copies have
drifted already:

1. **Host ports.** The CLI took `--allow-host-ports`, and the API no such field, until
   `SEC-host-ports-allowed-per-start`.
2. **The logins and the shared logins.** The CLI refuses `--logins host --share-logins` by clap's
   `conflicts_with`. The API accepts `"logins":"host","shareLogins":true` and refuses only a
   contradiction, such as `"logins":"none","shareLogins":true`.
3. **The collector.** The API passes `brood serve --otlp`; the CLI passes none.
4. **The pin of a host command.** The API takes `hostCommand`, the command a client was shown; the
   CLI takes none.
5. **The install of Claude Code.** The API masks the install where it runs a program in place of
   `claude`, its test seam; the CLI does not.
6. **A failed removal of data.** The CLI fails with the core's bare error. The API answers 500 with
   "the container of '…' is removed, its data of Claude Code not: …", and no body of what is gone.
7. **The file of the current Workspace.** The CLI reads `XDG_STATE_HOME` and `HOME` from the
   process (`workspace::current_file`). The API reads them through its env closure
   (`workspace::current_file_in`), as it reads every host path of the settings.

The steps before a start need `brood-core` alone. The guard needs a list of Sessions, which only
`brood-client` gives. `brood-core` must not depend on `brood-client`
([ARC-crates-with-local-api §2](ARC-crates-with-local-api.md)). The steps after a start need
both, which is why `after_start` sits in `brood-api`.

The CLI is no client of the API: it links `brood-core` and `brood-client` itself.
[API-ui-through-local-http-api §1](API-ui-through-local-http-api.md) binds every other UI. So the
steps can stand once only in a crate both link: `brood-core`, `brood-client`, or `brood-api`.

## Decision

We will hold the steps before a start and of a removal, and the guard of running Sessions, once
in `brood-core` for `brood-cli` and `brood-api`.

1. **One place.** `brood-core` must hold each of these steps once, in the module named:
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
   - `after_start` and `lifecycle` stay in `brood-api`, as
     [ARC-start-steps-in-one-place](ARC-start-steps-in-one-place.md) decides;
   - the install of Claude Code after a start stays in `after_start`;
   - the crate graph of [ARC-crates-with-local-api §2](ARC-crates-with-local-api.md) stays.
4. **The guard.** `ending` must take a closure that lists the running Sessions of the Workspace.
   - `ending` must decide when a list is needed: for a running Workspace, without `force`.
   - `ending` must refuse a paused Workspace, and one whose Sessions cannot be listed, with the
     reason.
   - `ending` must return the Sessions it found, and the caller decides what to do with them.
   - The CLI must ask on a terminal and refuse elsewhere. The API must answer `409` with them.
5. **The parts stay inside.** Once the steps stand in `brood-core`, these parts must be visible
   only inside `brood-core`:
   - `settings::Kept::start`, `workspace::start`, and `rebuild::rebuild`;
   - `workspace::remove` and `git_config::remove_after_workspace`;
   - `claude_data::remove_of`, `claude_data::remove_own_volume`, and `claude_data::remove_kept`.

   A UI that copies a step then fails to compile.
6. **The drifts.** Each drift of the Context is settled so:
   1. **Host ports:** as `SEC-host-ports-allowed-per-start` decides. `start_steps` must take the
      allowance of host ports from both UIs alike.
   2. **The logins:** `start_steps` must accept the shared logins together with the choice `host`.
      It must refuse the shared logins with any other choice, by one text of its own. The CLI must
      drop clap's `conflicts_with` between `--share-logins` and `--logins`. The shared logins mean
      `host`, as [SEC-logins-host-or-none §2](SEC-logins-host-or-none.md) says.
   3. **The collector:** `start_steps` must take the collector from its caller. `brood up` and
      `brood rebuild` must pass none. The API must pass the one of `brood serve --otlp`, as
      [OPS-one-collector-shown-per-signal §8](OPS-one-collector-shown-per-signal.md) prescribes.
   4. **The pin of a host command:** `start_steps` must take the pin from its caller. The CLI must
      pass none. The pin is the API's answer to a refusal of a host command: a client sends back
      the command it was shown.
   5. **The install of Claude Code:** the caller must choose it, as
      [ARC-start-steps-in-one-place §2](ARC-start-steps-in-one-place.md) says. The API must ask
      for no install where it runs a program in place of `claude`. That choice is the API's test
      seam, and it must stay.
   6. **A failed removal of data:** `removal` must return an error that carries what is gone: the
      Workspace, its container, and what became of git's volume. Its text is the API's of today.
      - The CLI must exit non-zero with that text.
      - The API must answer `500` with that text as `error`, and its body must carry `removed`,
        `container`, and `gitVolume` beside it.
      - A fault of git's volume must not stop the removal, and `removal` must report it. The
        volume goes only after the container, as
        [SEC-git-config-in-a-volume §14](SEC-git-config-in-a-volume.md) says.
   7. **The file of the current Workspace:** `removal` must take the env closure and find the file
      through it. The CLI must pass the process's env.

**Out of scope:**

- the steps after a start, which
  [ARC-start-steps-in-one-place](ARC-start-steps-in-one-place.md) decides;
- how `workspace::start` and `rebuild::rebuild` are cut inside, and the module of a start's
  phases;
- the exact words of each refusal, besides that each stands once in `brood-core`.

## Latitude

None.

## Alternatives considered

- **The steps after a start move into `brood-core` too** — they need `brood-client` for the Brood
  Server's connection, and `brood-core` must not depend on it
  ([ARC-crates-with-local-api §2](ARC-crates-with-local-api.md)). The move would change the crate
  graph by a superseding ADR, for steps that stand once already.
- **One function `brood_api::start` that composes `start_steps` and `after_start`** — the CLI and
  the API would make one call instead of two. Yet a rebuild finds its Workspace and runs the guard
  first. Between the two calls, each UI turns its own phases and notices into output. The function
  would take every closure of both, and save one line per UI.
- **All of it in `brood-api`** — the CLI calls `brood-api` already for `after_start`. Yet the
  steps before a start and a removal need no HTTP and no `brood-client`. In `brood-core` they are
  tested with the fake Backend, beside the functions they call.
- **The guard in `brood-client`** — it lists the Sessions there already. Yet it would need
  `workspace::Workspace` of `brood-core`, and `brood-client` must not depend on it.
- **Keep the copies, and a test that compares them** — a test can compare what the copies do for
  the options it knows. A new option lands in one copy and in no test.
- **The CLI as a client of the API** — one place by construction. Yet `brood up` would need a
  running `brood serve`, and every command would cross HTTP.

## Sources / Prior art

- The architecture review of 2026-12-25, which counted the commits named in the Context.
- The research of 2026-12-26 on the plan one-place-per-concept, which found the drifts of the
  Context in `crates/brood-cli/src/main.rs` and `crates/brood-api/src/lib.rs`.
- Rust's visibility `pub(crate)`, [The Rust Reference, Visibility and
  privacy](https://doc.rust-lang.org/reference/visibility-and-privacy.html), which lets the
  compiler refuse a call of a part from another crate.

## Consequences

- Positive: an option of a start, and a step of a removal, land once and reach both UIs.
- Positive: each drift has one answer, and a test of `brood-core` holds it.
- Positive: the compiler refuses a UI that calls a part of the steps on its own.
- Negative / trade-offs: a start crosses two crates, `start_steps` in `brood-core` and
  `after_start` in `brood-api`. Each UI keeps the two calls in order.
- Negative / trade-offs: `brood up --logins host --share-logins` starts where it was refused.
- Negative / trade-offs: `brood rm` whose data cannot be removed says what is gone in the API's
  words, not the core's bare error.
- Follow-ups: the move of the removal and the guard, and the move of the steps before a start,
  each in its own change of the plan one-place-per-concept.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- A structural test beside `crates/brood-cli/tests/crate_graph.rs` reads the sources of
  `brood-cli` and `brood-api`. It must fail where either names a part of clause 5. So each UI is
  seen to call the modules of clause 1.
- Unit tests of `brood-core` with the fake Backend must check each drift of clause 6:
  - the shared logins with `host` start, and with `none` are refused by the one text;
  - the collector, the pin, the allowance of host ports, and the choice of Claude Code's install
    reach the start as the caller gave them;
  - a removal whose data cannot be removed returns what is gone, after git's volume;
  - the file of the current Workspace follows the env closure.
- Unit tests of `ending` must check a Workspace that does not run, a paused one, one whose
  Sessions cannot be listed, one with Sessions, and `force`.
- Tests of the CLI and of the API must check a stop, a rebuild, and a removal of a paused
  Workspace. Each must answer with the reason `ending` returns.
- For each option of a start, a test must give it to the CLI's parser and to the API's parser. It
  must check that both hand the same input to `start_steps`.
- A test of the API must check the answer `500` of a failed removal of data, with its `removed`,
  `container`, and `gitVolume`.
- A test of the API must check that it asks for no install of Claude Code where it runs another
  program.
- A test of the CLI must check that a failed removal of data ends `brood rm` non-zero, with the
  text that `removal` returns.
