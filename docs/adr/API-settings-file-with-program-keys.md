# API-settings-file-with-program-keys: Brood keeps the user's settings in one JSON file on the host, under named keys kept apart by program, each of which holds without a new start of brood serve

- **Status:** 🟢 accepted
- **Date:** 2026-12-22
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood serve`, the file `brood/settings.json` in the host user's configuration, the settings dialog of the web UI
- **Supersedes:** [API-settings-file-of-named-keys](API-settings-file-of-named-keys.md)

## Context

G-40 asks that a setting changed by the CLI or in the UI hold for the next start by either, and that
an option given at the start win over it. G-41 asks that a change of the telemetry settings hold for
a running `brood serve` within seconds. `brood up` and the API's start run the same steps, and a UI
has the API alone ([API-ui-through-local-http-api §1](API-ui-through-local-http-api.md)). So the
user's defaults lie in one file on the host that both read and write.

[API-settings-file-of-named-keys](API-settings-file-of-named-keys.md), accepted on 2026-12-22,
decides that file and names each of its keys. On the same day the maintainer took decisions that
change its keys, carried by three proposed ADRs:

- [SEC-logins-given-from-host](SEC-logins-given-from-host.md) drops the profiles of logins. Each
  program's login is the host's or none. The key `logins.default`, whose grammar named profiles,
  gives way to `logins.claude` and `logins.gh`. `logins.gh` follows a GitHub remote by default. Its
  clause 7 makes a `logins.default` of an older Brood a key Brood does not know.
- [SEC-git-config-given-read-only](SEC-git-config-given-read-only.md) gives each Workspace a git
  configuration, the host's or a git profile's. It adds the keys `git.default` and `git.profiles`.
- [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) keeps Claude Code's
  data for each Workspace in a folder of its own. It adds the key `claude.dataFolder`.

The maintainer also asked that the settings of GitHub and of git stay strictly apart, and Claude
Code's settings apart from both. GitHub's settings only say whether `gh`'s login is given. Each
sibling states that rule for its own keys. The rule concerns the file as a whole, its keys and the
dialog that shows them, so this ADR states it once.

The accepted ADR also cites ADRs that are superseded now. Its clause 2 cites
[SEC-logins-sourced-per-program](SEC-logins-sourced-per-program.md) for `logins.default`. Its
clauses 2 and 4 cite
[SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md) for the trusted
sources, whose clauses 2 to 5 now stand as clauses 14 to 17 of
[SEC-logins-given-from-host](SEC-logins-given-from-host.md).

An accepted ADR is immutable
([NUC-decisions-are-proposed-then-accepted §6](NUC-decisions-are-proposed-then-accepted.md)). So
this ADR restates the decision whole. Clauses 1 to 10 keep their numbers, also where their text
changes, so that a citation of a clause moves by its identifier alone. Clause 11 is new.

G-30 still names a profile as a source of a login. The proposed
[SEC-logins-given-from-host](SEC-logins-given-from-host.md) hands the human a draft of G-30 without
profiles. No criterion names git's configuration or the place of Claude Code's data yet. G-5 and
G-6 start a Workspace from a local folder and from a Git URL. G-42 gives a new container the
variables of the telemetry, which the keys `telemetry.*` and `claude.telemetry*` set.

## Decision

We will keep the user's settings and trusted sources in one JSON file on the host, under the keys
this ADR names. The settings of Claude Code, of GitHub, and of git stand apart. The CLI and the API
share the file, and each change holds without a new start of `brood serve`.

1. **File.** It is `brood/settings.json` under `$XDG_CONFIG_HOME`, else under `~/.config`.
   - Brood must write it whole, by a rename, under a lock, with the mode `0600`.
   - Where the file is a symbolic link, Brood must write the file it links to. The link stays.
   - Without the file, each setting has its built-in value. Brood must not make the file before a
     setting changes.
2. **Settings.** These keys exist:

   | Key | Value | Built-in | Holds for | Topic |
   |---|---|---|---|---|
   | `logins.claude` | whether a local folder's new Workspace gets the host's login of Claude Code: `on` or `off` | `on` | the next start of a local folder that names no logins | Claude Code |
   | `logins.gh` | whether a local folder's new Workspace gets the host's login of `gh`: `auto`, `on`, or `off` | `auto`, by a GitHub remote | the next start of a local folder that names no logins | GitHub |
   | `logins.trusted` | an object of each trusted source and its choice of logins | `{}` | the next start of a Git URL | Git sources |
   | `git.default` | the choice of git: `host`, `none`, or a git profile's name | `host` | the next new Workspace that names no choice of git, of a local folder or a Git URL | git |
   | `git.profiles` | an object of each git profile's name and its `name`, `email`, and optional `signingKey` | `{}` | the next start that chooses a git profile, and each running Workspace that mounts it | git |
   | `start.claude` | whether a start installs Claude Code | `true` | the next start that asks neither way | Claude Code |
   | `start.gh` | whether a start installs `gh` | `true` | the next start that asks neither way | GitHub |
   | `start.cloneInto` | the absolute host folder a Git URL is cloned into, or `null` for the volume | `null` | the next start of a Git URL that names no folder | Git sources |
   | `claude.dataFolder` | the absolute host folder that holds each Workspace's folder of Claude Code's data, or `null` | `null`, for `brood/claude` under `$XDG_DATA_HOME`, else under `~/.local/share` | the next container | Claude Code |
   | `telemetry.otlp` | the base URL of the collector, or `null` | `null` | a running `brood serve`, and the next container | Telemetry |
   | `telemetry.protocol` | `http/protobuf`, `http/json`, or `grpc` | `http/protobuf` | a running `brood serve`, and the next container | Telemetry |
   | `telemetry.metrics` | whether metrics are sent | `true` | a running `brood serve`, and the next container | Telemetry |
   | `telemetry.logs` | whether logs are sent | `true` | a running `brood serve`, and the next container | Telemetry |
   | `telemetry.traces` | whether traces are sent | `true` | a running `brood serve`, and the next container | Telemetry |
   | `telemetry.metricInterval` | milliseconds, at least 1000 | `60000` | a running `brood serve`, and the next container | Telemetry |
   | `claude.telemetry` | whether Claude Code sends | `true` | the next container | Claude Code |
   | `claude.telemetryTraces` | whether Claude Code sends traces too, a beta | `true` | the next container | Claude Code |
   | `claude.telemetryLogInterval` | milliseconds, at least 1000 | `5000` | the next container | Claude Code |
   | `claude.telemetryRepository` | whether Claude Code names the repository | `true` | the next container | Claude Code |

   - [SEC-logins-given-from-host §7](SEC-logins-given-from-host.md) decides what `logins.claude`
     and `logins.gh` give. Its clause 18 decides what a GitHub remote is.
   - [SEC-logins-given-from-host §14](SEC-logins-given-from-host.md) to its clause 17 decide what
     `logins.trusted` gives.
   - [SEC-git-config-given-read-only §2](SEC-git-config-given-read-only.md) decides what
     `git.default` gives. Its clause 3 decides what `git.profiles` holds.
   - [OPS-claude-data-kept-per-workspace §1](OPS-claude-data-kept-per-workspace.md) decides what
     `claude.dataFolder` gives and which values it refuses.
   - [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md) decides what the
     keys `telemetry.*` and `claude.telemetry*` do, and the variables they set in a container.
   - Where that ADR says the settings `claude.*`, it means the keys `claude.telemetry*` alone.
   - `claude.dataFolder` is no setting of the telemetry. That ADR does not decide it.
   - *The next container* is the next one Brood creates, by a start or a rebuild.
   - A further key may come without an ADR only where it gives a default to an option that exists.
     Any other key needs an ADR.
   - `brood-core` lists every key, this table's and those that came as mere defaults.
   - The key `logins.default` of an older Brood is no key of this table.
3. **Precedence.** An option of the call wins over a variable, a variable over the file, and the
   file over the built-in value.
   - Only `telemetry.otlp` has a variable: `OTEL_EXPORTER_OTLP_ENDPOINT` names the collector.
   - `OTEL_SDK_DISABLED=true` turns telemetry off, and wins over `--otlp` too.
   - No variable of the host sets another key.
4. **No protection by default.** No setting may stand in for `--allow-host-command`,
   `--allow-host-ports`, or `--display`.
   - No setting but `logins.trusted` may give a login to a Git URL.
   - `logins.trusted` gives one only as
     [SEC-logins-given-from-host §14](SEC-logins-given-from-host.md) to its clause 17 say.
   - `logins.claude` and `logins.gh` must give a Git URL no login, `logins.gh` `auto` included.
   - `git.default` gives a Git URL's Workspace a git configuration. That is no login.
5. **No secret.** No setting holds a token, a password, a private key, or a header of the
   collector.
   - The settings must refuse a URL of the collector with a user, a query, or a fragment.
   - The settings must refuse a `signingKey` that holds a private key.
6. **Faults.** A command that reads the file must refuse where it is no valid JSON or a value is
   not allowed. It must name the file and the key.
   - Brood must keep a key it does not know, and name it once for each run.
   - A `logins.default` of an older Brood is such a key. Brood reads nothing of it
     ([SEC-logins-given-from-host §7](SEC-logins-given-from-host.md)).
   - An older Brood may have written a value this Brood does not allow. A trusted entry that names
     a profile is one. Brood refuses it as any value not allowed.
   - Where a value is allowed alone and not beside another key, Brood must refuse it.
   - Such a refusal names both keys, such as a `git.default` that names no git profile.
7. **CLI.** `brood settings` lists each setting with its value and where the value comes from.
   - A value that a variable gives is listed without a user, a password, or a query.
   - `brood settings <key> <value>` sets one, and `brood settings --unset <key>` takes it back.
   - For `logins.trusted` and `git.profiles`, the value is the whole object as JSON.
   - `brood settings` must refuse to set `logins.default`, as any key it does not know.
   - `brood logins trust` and `brood logins untrust` change one entry under the lock of clause 1.
8. **API.** `GET /api/v1/settings` answers the same list.
   - The answer also names each key of the file that Brood does not know.
   - It also says whether a start would now give a container the variables of the telemetry.
   - `PATCH /api/v1/settings` changes the keys it names, all or none.
   - It refuses an unknown key or a value not allowed with status 400. `logins.default` counts as
     unknown.
   - It replaces `logins.trusted` and `git.profiles` each as a whole.
   - It refuses with status 409 a change that removes a git profile in use. The refusal names the
     git profile and what names it, as
     [SEC-git-config-given-read-only §12](SEC-git-config-given-read-only.md) says.
9. **When it holds.** Each start must read the file anew.
   - `brood serve` must take up a change of the keys `telemetry.*` while it runs, whether the API,
     the CLI, or an editor made it, as
     [OPS-one-collector-shown-per-signal §3](OPS-one-collector-shown-per-signal.md) says.
   - Where the CLI or the API changes `git.profiles`, Brood must write the files of each changed
     git profile within the same change.
   - [SEC-git-config-given-read-only §6](SEC-git-config-given-read-only.md) decides those files.
   - A change of `git.profiles` by an editor reaches those files at the next start that chooses
     the git profile.
   - No other key may wait for a new start of `brood serve`.
   - The API must not answer `waitsForServe`, since no setting waits.
10. **The browser's own.** What concerns one browser alone, such as its colours, stays in that
    browser's storage and out of the file and the API.
11. **Apart by program.** Each key belongs to the one topic the table of clause 2 names.
    - The topics are Claude Code, GitHub, git, Git sources, and Telemetry.
    - A value of a key of Claude Code, GitHub, or git must name nothing of another of the three.
    - So no key of git may name a login or `gh`.
    - No key of GitHub or of the logins may name a git profile.
    - No key of GitHub or of git may name `claude.dataFolder` or a folder of Claude Code's data.
    - A change of a key must leave the value of each key of another topic as it was.
    - The web UI's settings must show each topic in a section of its own.
    - A section must offer only its topic's keys.
    - The section of GitHub must say that it gives only `gh`'s login and installation.

**Out of scope:**

- settings of one project or one Workspace, and settings read from a repository;
- settings shared between hosts or users;
- the look of the dialog, and its sections beyond those of clause 11;
- moving the folders of Claude Code's data when `claude.dataFolder` changes.

## Latitude

None.

## Alternatives considered

- **Revise the old ADR in place** — one record fewer. An accepted ADR is immutable
  ([NUC-decisions-are-proposed-then-accepted §6](NUC-decisions-are-proposed-then-accepted.md)).
- **Leave the keys to the three sibling ADRs** — no supersession here. The table of the accepted
  ADR would then name `logins.default` and miss five keys, and a reader would again have to read
  the code to learn which keys exist. That is how the list before it went stale.
- **Leave the rule of the topics to the siblings** — each states it for its own keys. Then no ADR
  says it of the whole file, and a fourth topic would need the rule written again.
- **Prefix each key by its topic, such as `claude.login` and `gh.login`** — the topic stands in the
  key. [SEC-logins-given-from-host §7](SEC-logins-given-from-host.md) named the keys
  `logins.claude` and `logins.gh`, beside `logins.trusted`. A rename would also move `start.claude`
  and `start.gh`, two keys that users have written, for no change of what they do.
- **A file for each topic** — the separation by the file system. But a change of several topics at
  once, such as a reset, needs several locks, and the trusted sources name both programs.
- **One key `logins.default` with a grammar of `on`, `off`, and `auto` per program** — no change of
  the file. The maintainer chose two keys, so that each section of the dialog changes its own.
- **Read `logins.default` where neither new key stands** — no setting is lost by the update. But
  it costs a special case in clauses 6 to 8, and the maintainer decided on 2026-12-22 that the
  settings of an older Brood need not work on. So `logins.default` is a key Brood does not know: a
  user who set `none` gets both logins at the next start, until they set the new keys, as
  [SEC-logins-given-from-host](SEC-logins-given-from-host.md) says.
- **A command of its own for git profiles, as `brood logins trust` is for the trusted sources** —
  one profile changes without the others on a terminal. Nothing asked for it yet. The web UI's form
  changes one at a time already, and the CLI takes the whole object like `logins.trusted`.
- **One ADR for the settings and telemetry together** — one record to read. The maintainer chose
  two on 2026-12-22: the file and its keys concern every start, telemetry only the export and the
  containers' variables.
- **Read the file as `brood serve` starts** — an earlier decision, with one export for each run. It
  did not stand: the user saw no data of Brood and no reason for it.
- **Take up only a change made through the API** — nothing to look at in between. A change by
  `brood settings` would still wait, against G-40.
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

- The XDG Base Directory Specification, `$XDG_CONFIG_HOME` and `$XDG_DATA_HOME` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- Docker's `~/.docker/config.json` and Claude Code's `settings.json`, each one JSON file that a tool
  and its user both write.
- [ARC-workspaces-recorded-as-container-labels §5](ARC-workspaces-recorded-as-container-labels.md),
  the one file Brood keeps besides.
- `crates/brood-core/src/settings.rs`, `crates/brood-api/src/settings.rs`, and
  `crates/brood-api/web/settings.js` with the dialog in `crates/brood-api/web/index.html`, read on
  2026-12-22. The dialog has sections for Claude Code, GitHub, Git sources, and Telemetry, and
  none for git. `logins.default` and the profiles appear in the sections of Claude Code and GitHub.
- The proposed siblings [SEC-logins-given-from-host](SEC-logins-given-from-host.md),
  [SEC-git-config-given-read-only](SEC-git-config-given-read-only.md), and
  [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md), read on 2026-12-22.

## Consequences

- Positive: a default holds for the CLI, the web UI, and any other client of the API.
- Positive: a reader finds every key in one table, with when it holds and its topic.
- Positive: the settings of Claude Code, of GitHub, and of git change apart, in the file and in
  the dialog. A change of git's identity cannot give or withhold `gh`'s login.
- Positive: a collector named in the dialog gets data without a new start.
- Positive: the list says where each value comes from, so a variable that wins is no riddle.
- Negative / trade-offs: a new key that is no mere default costs a superseding ADR, since the table
  of an accepted ADR does not change.
- Negative / trade-offs: what `brood up <folder>` does depends on a file besides its options. With
  `logins.gh` `auto`, it depends on the folder's remotes too.
- Negative / trade-offs: JSON takes no comment.
- Negative / trade-offs: each key is a public interface, which a later version keeps or moves.
  `logins.default` goes now, unread. A user who set it sets `logins.claude` and `logins.gh` anew.
  An older Brood that reads the file after a newer one wrote it finds no `logins.default`, and
  gives each local folder the host's logins.
- Negative / trade-offs: two clients that change `logins.trusted` or `git.profiles` through the API
  at once can lose an entry, since each sends the whole object.
- Negative / trade-offs: the topic of a key is not its prefix. `logins.claude` belongs to Claude
  Code, `logins.gh` to GitHub, and `logins.trusted` to the Git sources. The table says it.
- Negative / trade-offs: the section *Git sources* and the section of git have near names. The
  first concerns Git URLs and their logins, the second the git configuration.
- Follow-ups: the glossary's entry for a git profile, and the removal of *Profile*, as the siblings
  say.
- Follow-ups: [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md) claims
  the settings `claude.*` in its *Applies to* and its clauses 2, 8, and 10. Since
  `claude.dataFolder` came, that wording takes in a key it does not decide. Clause 2 here reads it
  as `claude.telemetry*`. A later revision of that ADR narrows the wording.

The clauses, old and new:

| Old clause | New clause | What changed |
|---|---|---|
| 1 | 1 | nothing |
| 2 | 2 | `logins.default` goes; `logins.claude`, `logins.gh`, `git.default`, `git.profiles`, and `claude.dataFolder` come; a column of the topic; citations of the ADRs in force |
| 3 | 3 | nothing |
| 4 | 4 | cites [SEC-logins-given-from-host §14](SEC-logins-given-from-host.md) to its clause 17; no Git URL login by `logins.gh` `auto`; git's configuration is no login |
| 5 | 5 | no private key, and a `signingKey` with one is refused |
| 6 | 6 | `logins.default` a key Brood does not know; an older value not allowed refused; a value refused beside another key |
| 7 | 7 | `git.profiles` as a whole object; `logins.default` refused as unknown |
| 8 | 8 | `git.profiles` replaced as a whole; `logins.default` unknown; 409 for a git profile in use |
| 9 | 9 | a change of `git.profiles` writes its files at once |
| 10 | 10 | nothing |
| — | 11 | new: the topics, apart in the file and in the dialog |

Each clause keeps its number, so the citations move by the identifier alone, with the map line
`API-settings-file-of-named-keys API-settings-file-with-program-keys`. A marker that names the
superseded ADR moves here, and keeps every other identifier it names.

## Enforcement

Each test cites this ADR with a `Verifies:` marker, once the citations of the ADR it supersedes
move to it. These tests keep what they check and move by the map:

- in `crates/brood-core/src/settings.rs`, the tests of the module that cite the old ADR;
- in the same file, `a_git_url_gets_nothing_that_protects_the_host_from_the_settings`,
  `one_trusted_source_is_set_and_taken_off_beside_the_others`, and
  `a_workspace_gets_the_variables_of_the_telemetry_only_while_it_is_on`;
- `a_default_folder_to_clone_into_leaves_a_url_in_the_volume_where_it_runs_there`, in
  `crates/brood-core/src/workspace.rs`;
- `the_settings_are_read_changed_and_hold_for_the_next_start`,
  `the_next_container_gets_the_telemetrys_variables_once_it_is_on`, and
  `a_change_of_the_collector_holds_while_serve_runs`, in `crates/brood-api/tests/api.rs`;
- the tests of the log's pauses in `crates/brood-api/tests/api.rs` that cite the old ADR;
- `a_signal_or_the_protocol_changed_in_the_file_holds_within_seconds`, in the same file;
- `no_export_begins_once_it_is_shut_down_and_each_pause_of_the_logs_is_known`, in
  `crates/brood-api/src/telemetry.rs`;
- the tests of `crates/brood-cli/tests/settings.rs` that cite the old ADR, but the one below;
- `the_folder_git_urls_are_cloned_into_is_chosen_among_the_hosts_folders`, in
  `crates/brood-api/tests/page/mod.rs`.

These tests change, since they set `logins.default` or a profile:

- `a_change_not_allowed_changes_nothing`, in `crates/brood-core/src/settings.rs`, refuses values of
  `logins.claude`, `logins.gh`, `git.default`, and `git.profiles` in place of `logins.default`;
- `a_choice_is_a_menu_or_segments_of_the_page_and_sets_what_its_select_holds`, in
  `crates/brood-api/tests/page/mod.rs`, sets the keys of the logins without a profile;
- `login_profiles_are_added_listed_and_never_removed_unasked`, in
  `crates/brood-cli/tests/settings.rs`, goes with the profiles, as
  [SEC-logins-given-from-host](SEC-logins-given-from-host.md) says.

New tests check these:

- a unit test lists each key of clause 2 with its built-in value, and no `logins.default`;
- a unit test reads a `logins.default` with neither new key, gives both their built-in values,
  and names `logins.default` as a key it does not know;
- a test of the CLI and one of the API refuse to set `logins.default`, without a change of the
  file;
- a unit test refuses a `git.default` that names no git profile in the same change, naming both
  keys;
- a unit test refuses a `signingKey` with a private key, and a `claude.dataFolder` of a relative
  path;
- a unit test changes each key of one topic and finds each key of every other topic as it was;
- a test of the API refuses with 409 the removal of a git profile that `git.default` names;
- a unit test changes `git.profiles` through `brood-core` and finds the git profile's file written;
- a unit test starts a Git URL with `logins.claude` `on`, `logins.gh` `on`, and a GitHub URL. The
  request holds no login;
- `crates/brood-cli/tests/handbook.rs` holds the handbook's table of commands to `brood settings`;
- a test of the page in `crates/brood-api/tests/page/mod.rs` finds the sections of Claude Code,
  GitHub, and git. Each offers only its topic's keys.

**Not mechanically decidable:** that the table of clause 2 names every key, and the right topic for
each. No test compares it with the list of `brood-core`. A review compares them when a key comes or
goes.
