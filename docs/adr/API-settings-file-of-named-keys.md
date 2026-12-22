# API-settings-file-of-named-keys: Brood keeps the user's settings in one JSON file on the host, under named keys, each of which holds without a new start of brood serve

- **Status:** ⚪ superseded by [API-settings-file-with-program-keys](API-settings-file-with-program-keys.md)
- **Date:** 2026-12-22
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood serve`, the file `brood/settings.json` in the host user's configuration, the settings dialog of the web UI
- **Supersedes:** [API-settings-hold-without-restart](API-settings-hold-without-restart.md)

## Context

G-37 asks that a setting changed by the CLI or in the UI hold for the next start by either, that an
option given at the start win over it, and that a change of the telemetry settings hold for a
running `brood serve` within seconds. `brood up` and the API's start run the same steps, and a UI
has the API alone ([API-ui-through-local-http-api §1](API-ui-through-local-http-api.md)). So the
user's defaults lie in one file on the host that both read and write.

A default gives no login to a Git URL, since a setting made once and forgotten is no instruction
for a repository started later. An entry of the trusted sources names the repository or its owner
([SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md)). It is an
instruction of the user, and no default. The list needs a place that the CLI and the API share, and
that no repository can write. The file of the settings is one.

[API-settings-hold-without-restart](API-settings-hold-without-restart.md) decided this file. The
design revision of 2026-12-22 found that it no longer says what the code does:

- Its list of settings names five keys. The settings of `brood-core` hold fifteen, `start.gh`, the
  keys `telemetry.*`, and the keys `claude.*` among them.
- It let a key come without an ADR where the key only gives a default to an option that exists.
  The keys of telemetry are no such default, so they came by the decision on telemetry alone.
- It has `brood serve` take up a change of `telemetry.otlp` alone. The code and the decision on
  telemetry take up every key of telemetry.

On 2026-12-22 the maintainer decided on two ADRs: this one for the file and its keys, and
[OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md) for telemetry. This ADR
states the decision on the file whole. It changes nothing the code does. It keeps the numbers of
the clauses it replaces, so that a citation of a clause moves by its identifier alone.

## Decision

We will keep the user's settings and trusted sources in one JSON file on the host, under the keys
this ADR names. The CLI and the API share it, and each change holds without a new start of
`brood serve`.

1. **File.** It is `brood/settings.json` under `$XDG_CONFIG_HOME`, else under `~/.config`.
   - Brood must write it whole, by a rename, under a lock, with the mode `0600`.
   - Where the file is a symbolic link, Brood must write the file it links to. The link stays.
   - Without the file, each setting has its built-in value. Brood must not make the file before a
     setting changes.
2. **Settings.** These keys exist:

   | Key | Value | Built-in | Holds for |
   |---|---|---|---|
   | `logins.default` | the choice of logins for a local folder: `host`, `none`, a profile's name, or a source for each program, such as `host:claude,work:gh` | `host` | the next start of a local folder that names no logins |
   | `logins.trusted` | an object of each trusted source and its choice of logins | `{}` | the next start of a Git URL |
   | `start.claude` | whether a start installs Claude Code | `true` | the next start that asks neither way |
   | `start.gh` | whether a start installs `gh` | `true` | the next start that asks neither way |
   | `start.cloneInto` | the absolute host folder a Git URL is cloned into, or `null` for the volume | `null` | the next start of a Git URL that names no folder |
   | `telemetry.otlp` | the base URL of the collector, or `null` | `null` | a running `brood serve`, and the next container |
   | `telemetry.protocol` | `http/protobuf`, `http/json`, or `grpc` | `http/protobuf` | a running `brood serve`, and the next container |
   | `telemetry.metrics` | whether metrics are sent | `true` | a running `brood serve`, and the next container |
   | `telemetry.logs` | whether logs are sent | `true` | a running `brood serve`, and the next container |
   | `telemetry.traces` | whether traces are sent | `true` | a running `brood serve`, and the next container |
   | `telemetry.metricInterval` | milliseconds, at least 1000 | `60000` | a running `brood serve`, and the next container |
   | `claude.telemetry` | whether Claude Code sends | `true` | the next container |
   | `claude.telemetryTraces` | whether Claude Code sends traces too, a beta | `true` | the next container |
   | `claude.telemetryLogInterval` | milliseconds, at least 1000 | `5000` | the next container |
   | `claude.telemetryRepository` | whether Claude Code names the repository | `true` | the next container |

   - [SEC-logins-sourced-per-program §7](SEC-logins-sourced-per-program.md) decides what
     `logins.default` gives.
     [SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md) decides what
     `logins.trusted` gives.
   - [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md) decides what the
     keys `telemetry.*` and `claude.*` do, and the variables they set in a container.
   - *The next container* is the next one Brood creates, by a start or a rebuild.
   - A further key may come without an ADR only where it gives a default to an option that exists.
     Any other key needs an ADR.
   - `brood-core` lists every key, this table's and those that came as mere defaults.
3. **Precedence.** An option of the call wins over a variable, a variable over the file, and the
   file over the built-in value.
   - Only `telemetry.otlp` has a variable: `OTEL_EXPORTER_OTLP_ENDPOINT` names the collector.
   - `OTEL_SDK_DISABLED=true` turns telemetry off, and wins over `--otlp` too.
   - No variable of the host sets another key.
4. **No protection by default.** No setting may stand in for `--allow-host-command`,
   `--allow-host-ports`, or `--display`. No setting but `logins.trusted` may give a login to a Git
   URL, and it only as [SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md)
   says in its clauses 2 to 5.
5. **No secret.** No setting holds a token, a password, or a header of the collector.
   - The settings must refuse a URL of the collector with a user, a query, or a fragment.
6. **Faults.** A command that reads the file must refuse where it is no valid JSON or a value is
   not allowed. It must name the file and the key. Brood must keep a key it does not know, and name
   it once for each run.
7. **CLI.** `brood settings` lists each setting with its value and where the value comes from.
   - A value that a variable gives is listed without a user, a password, or a query.
   - `brood settings <key> <value>` sets one, and `brood settings --unset <key>` takes it back.
   - For `logins.trusted`, the value is the whole object as JSON.
   - `brood logins trust` and `brood logins untrust` change one entry under the lock of clause 1.
8. **API.** `GET /api/v1/settings` answers the same list.
   - The answer also names each key of the file that Brood does not know.
   - It also says whether a start would now give a container the variables of the telemetry.
   - `PATCH /api/v1/settings` changes the keys it names, all or none.
   - It refuses an unknown key or a value not allowed with status 400.
   - It replaces `logins.trusted` as a whole.
9. **When it holds.** Each start must read the file anew.
   - `brood serve` must take up a change of the keys `telemetry.*` while it runs, whether the API,
     the CLI, or an editor made it, as
     [OPS-one-collector-shown-per-signal §3](OPS-one-collector-shown-per-signal.md) says.
   - No other key may wait for a new start of `brood serve`.
   - The API must not answer `waitsForServe`, since no setting waits.
10. **The browser's own.** What concerns one browser alone, such as its colours, stays in that
    browser's storage and out of the file and the API.

**Out of scope:**

- settings of one project or one Workspace, and settings read from a repository;
- settings shared between hosts or users;
- the look of the dialog and which of its sections exist.

## Latitude

None.

## Alternatives considered

- **Revise the old ADR in place** — one record fewer. An accepted ADR is immutable
  ([NUC-decisions-are-proposed-then-accepted §6](NUC-decisions-are-proposed-then-accepted.md)).
- **One ADR for the settings and telemetry together** — one record to read. The maintainer chose
  two on 2026-12-22: the file and its keys concern every start, telemetry only the export and the
  containers' variables.
- **Name only the keys that are no mere default** — a shorter table. A reader would still have to
  read the code to learn which keys exist, and the old list went stale exactly so.
- **Read the file as `brood serve` starts** — an earlier decision, with one export for each run. It
  did not stand: the user saw no data of Brood and no reason for it.
- **Take up only a change made through the API** — nothing to look at in between. A change by
  `brood settings` would still wait, against G-37.
- **Watch the file by `inotify`** — no delay, but a dependency or code for one platform. A look
  every few seconds costs one read of a small file.
- **The browser's storage for all** — nothing on the host to keep, but the CLI does not see it, and
  each browser has its own.
- **Variables alone** — the CLI reads them at no cost. The web UI cannot set them, and a
  `brood serve` that runs does not see a change.
- **TOML or YAML** — kinder to write by hand, and a new dependency for a file that `brood settings`
  and the UI write.
- **A file for each setting, as for the current Workspace** — no format at all, but no change of
  several settings at once and no one place to look at.
- **No setting that gives a Git URL a login** — an earlier decision. It did not stand: an entry that
  names the repository or its owner is an instruction of the user, and no default.
- **A file of its own for the trusted sources** — the list stands apart from mere defaults. But it
  needs a second lock, a second reader, and a second place to look at.
- **One setting for each entry** — one entry changes without the others, but a key would hold a
  repository's name, and the list of settings would have no fixed keys.
- **Defaults for the protecting options too** — fewer words at each start, and code nobody read gets
  the host because of a click long ago.

## Sources / Prior art

- The XDG Base Directory Specification, `$XDG_CONFIG_HOME` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- Docker's `~/.docker/config.json` and Claude Code's `settings.json`, each one JSON file that a tool
  and its user both write.
- [ARC-workspaces-recorded-as-container-labels §5](ARC-workspaces-recorded-as-container-labels.md),
  the one file Brood keeps besides.
- `crates/brood-core/src/settings.rs`, read on 2026-12-22 for the keys, their values, and their
  built-in values.

## Consequences

- Positive: a default holds for the CLI, the web UI, and any other client of the API.
- Positive: a reader finds every key in one table, with when it holds.
- Positive: a collector named in the dialog gets data without a new start.
- Positive: the list says where each value comes from, so a variable that wins is no riddle.
- Negative / trade-offs: a new key that is no mere default costs a superseding ADR, since the table
  of an accepted ADR does not change.
- Negative / trade-offs: what `brood up <folder>` does depends on a file besides its options.
- Negative / trade-offs: JSON takes no comment.
- Negative / trade-offs: each key is a public interface, which a later version keeps or moves.
- Negative / trade-offs: two clients that change `logins.trusted` through the API at once can lose
  an entry, since each sends the whole object.
- Follow-ups: at the acceptance, the citations of the superseded ADR move by a map. Its clause 9
  moves to
  [OPS-one-collector-shown-per-signal §3](OPS-one-collector-shown-per-signal.md), and its other
  clauses keep their numbers here. A marker that names the superseded ADR alone moves here alone.
  The test `a_change_of_the_collector_holds_while_serve_runs` of `crates/brood-api/tests/api.rs`
  decides [OPS-one-collector-shown-per-signal §3](OPS-one-collector-shown-per-signal.md) as well,
  so its marker gets that ADR by hand.

## Enforcement

Each test cites this ADR with a `Verifies:` marker, once the citations of the ADR it supersedes move
to it.

- Unit tests of `brood-core` in `crates/brood-core/src/settings.rs` check the file's place and
  mode, the precedence, the faults, and a key that is not known. One writes from two threads and
  loses no change.
- A unit test starts a Git URL that no entry names, with every setting set. The request holds no
  protecting option and no login. With an entry that names it, the request holds that login and
  still no protecting option.
- A unit test refuses a `logins.trusted` with a wrong source, a wrong choice, or a profile that does
  not exist, without a change of the file.
- A test of the API in `crates/brood-api/tests/api.rs` reads and changes the settings, and refuses a
  wrong one without a change of the file.
- `crates/brood-cli/tests/handbook.rs` holds the handbook's table of commands to `brood settings`.
- Tests that decide this ADR and
  [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md) together cite both:
  - `a_change_of_the_collector_holds_while_serve_runs` and
    `a_signal_or_the_protocol_changed_in_the_file_holds_within_seconds` decide clause 9 here;
  - `the_next_container_gets_the_telemetrys_variables_once_it_is_on` and
    `a_workspace_gets_the_variables_of_the_telemetry_only_while_it_is_on` decide clauses 2 and 9
    here for the next container;
  - `a_line_written_in_each_of_two_pauses_within_seconds_arrives_once`,
    `no_line_written_across_a_short_pause_arrives_twice`, and
    `a_line_held_back_by_a_pause_arrives_once_a_second_pause_begins_before_it_is_read_again`
    decide clause 9 here: a change of the settings loses no line of a Workspace's log.

**Not mechanically decidable:** that the table of clause 2 names every key. No test compares it with
the list of `brood-core`. A review compares them when a key comes or goes.
