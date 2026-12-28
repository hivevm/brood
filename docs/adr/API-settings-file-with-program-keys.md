# API-settings-file-with-program-keys: Brood keeps the user's settings in one JSON file on the host, under named keys kept apart by program, each of which holds without a new start of brood serve

- **Status:** 🟢 accepted
- **Date:** 2026-12-22
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood serve`, the file `brood/settings.json` in the host user's configuration, the settings dialog of the web UI

## Context

G-40 asks that a setting changed by the CLI or in the UI hold for the next start by either, and that
an option given at the start win over it. G-41 asks that a running `brood serve` take up a change of
the telemetry settings within 10 seconds. `brood up` and the API's start run the same steps, and a
UI has the API alone ([API-ui-through-local-http-api §1](API-ui-through-local-http-api.md)). So the
user's defaults lie in one file on the host that both read and write.

A default gives no login to a Git URL, since a setting made once and forgotten is no instruction for
a repository started later. An entry of the trusted sources names the repository or its owner
([SEC-logins-host-or-none-chosen §14](SEC-logins-host-or-none-chosen.md)). It is an instruction of
the user, and no default. The list needs a place that the CLI and the API share, and that no
repository can write. The file of the settings is one.

Three ADRs decide what some keys of the file give:

- [SEC-logins-host-or-none-chosen](SEC-logins-host-or-none-chosen.md) gives each program's login
  from the host or not at all, with no profiles of logins. Its keys are `logins.claude` and
  `logins.gh`. `logins.gh` follows a GitHub remote by default. G-30 asks for these choices.
- [SEC-git-config-in-a-volume](SEC-git-config-in-a-volume.md) gives each Workspace a git
  configuration, the host's or a git profile's, as G-31 asks. Its keys are `git.default` and
  `git.profiles`.
- [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md) keeps Claude Code's
  data for each Workspace in a folder of its own, as G-32 asks. Its key is `claude.dataFolder`.

[OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md) decides what the keys of
the telemetry do. G-42 gives a new container the variables of the telemetry, which the keys
`telemetry.*` and `claude.telemetry*` set. G-5 and G-6 start a Workspace from a local folder and
from a Git URL.

The maintainer asked on 2026-12-22 that the settings of GitHub and of git stay strictly apart, and
Claude Code's settings apart from both. GitHub's settings only say whether `gh`'s login is given.
Each of those ADRs states that rule for its own keys. The rule concerns the file as a whole, its
keys and the dialog that shows them, so this ADR states it once.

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

   - [SEC-logins-host-or-none-chosen §7](SEC-logins-host-or-none-chosen.md) decides what
     `logins.claude` and `logins.gh` give. Its clause 18 decides what a GitHub remote is.
   - [SEC-logins-host-or-none-chosen §14](SEC-logins-host-or-none-chosen.md) to its clause 17 decide
     what `logins.trusted` gives.
   - [SEC-git-config-in-a-volume §2](SEC-git-config-in-a-volume.md) decides what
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
     [SEC-logins-host-or-none-chosen §14](SEC-logins-host-or-none-chosen.md) to its clause 17 say.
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
     ([SEC-logins-host-or-none-chosen §7](SEC-logins-host-or-none-chosen.md)).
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
     [SEC-git-config-in-a-volume §15](SEC-git-config-in-a-volume.md) says.
9. **When it holds.** Each start must read the file anew.
   - `brood serve` must take up a change of the keys `telemetry.*` while it runs, whether the API,
     the CLI, or an editor made it, as
     [OPS-one-collector-shown-per-signal §3](OPS-one-collector-shown-per-signal.md) says.
   - Where the CLI or the API changes `git.profiles`, Brood must write the files of each changed
     git profile within the same change.
   - [SEC-git-config-in-a-volume §17](SEC-git-config-in-a-volume.md) decides those files.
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

- **The file and five keys, read as `brood serve` starts** — an earlier decision, of 2026-12-19. It
  named `logins.default`, `logins.trusted`, `start.claude`, `start.cloneInto`, and
  `telemetry.otlp`, and let a further key come without an ADR where it gives a default to an option
  that exists. `brood serve` read `telemetry.otlp` as it started, and the API said that a change
  waits for the next start, with one export for each run. It did not stand: a new container took up
  its telemetry at once, so the user saw its data and none of Brood, and no reason for it.
- **The same five keys, and a change of `telemetry.otlp` alone taken up while `brood serve` runs**
  — an earlier decision, of 2026-12-20. A change of the file had no effect on the export where
  `--otlp` or a variable named the collector. It did not stand: by 2026-12-22 the code held fifteen
  keys, `start.gh`, the keys `telemetry.*`, and the keys `claude.*` among them. The keys of the
  telemetry were no mere defaults, so they came by the decision on telemetry alone. The code took
  up every key of the telemetry, and followed the protocol, the signals, and the interval of the
  file under `--otlp` too.
- **One key `logins.default` for the logins of a local folder** — an earlier decision, of
  2026-12-22. It took `host`, `none`, a profile's name, or a source for each program, such as
  `host:claude,work:gh`. It named every key of that day in one table. It did not stand: on the same
  day the maintainer dropped the profiles of logins, gave each program a key of its own, and added
  the keys of git and `claude.dataFolder`.
- **Leave the keys to the ADRs of each topic** — no table of every key here. A reader would again
  have to read the code to learn which keys exist. That is how the list of five keys went stale.
- **Leave the rule of the topics to the ADRs of each topic** — each states it for its own keys.
  Then no ADR says it of the whole file, and a fourth topic would need the rule written again.
- **Prefix each key by its topic, such as `claude.login` and `gh.login`** — the topic stands in the
  key. [SEC-logins-host-or-none-chosen §7](SEC-logins-host-or-none-chosen.md) names the keys
  `logins.claude` and `logins.gh`, beside `logins.trusted`. A rename would also move `start.claude`
  and `start.gh`, two keys that users have written, for no change of what they do.
- **A file for each topic** — the separation by the file system. But a change of several topics at
  once, such as a reset, needs several locks, and the trusted sources name both programs.
- **One key `logins.default` with a grammar of `on`, `off`, and `auto` per program** — no change of
  the file. The maintainer chose two keys, so that each section of the dialog changes its own.
- **Read `logins.default` where neither new key stands** — no setting is lost by the update. But it
  costs a special case in clauses 6 to 8, and the maintainer decided on 2026-12-22 that the settings
  of an older Brood need not work on. So `logins.default` is a key Brood does not know: a user who
  set `none` gets both logins at the next start, until they set the new keys, as
  [SEC-logins-host-or-none-chosen §7](SEC-logins-host-or-none-chosen.md) says.
- **A command of its own for git profiles, as `brood logins trust` is for the trusted sources** —
  one profile changes without the others on a terminal. Nothing asked for it yet. The web UI's form
  changes one at a time already, and the CLI takes the whole object like `logins.trusted`.
- **One ADR for the settings and telemetry together** — one record to read. The maintainer chose
  two on 2026-12-22: the file and its keys concern every start, telemetry only the export and the
  containers' variables.
- **Take up only a change made through the API** — nothing to look at in between. A change by
  `brood settings` would still wait for a new start of `brood serve`, against G-41.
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
- [ARC-record-labels-in-one-module §5](ARC-record-labels-in-one-module.md), the one file Brood
  keeps besides.
- `crates/brood-core/src/settings.rs`, `crates/brood-api/src/settings.rs`, and
  `crates/brood-api/web/settings.js` with the dialog in `crates/brood-api/web/index.html`. The
  dialog has the sections Claude Code, GitHub, git, Git sources, and Telemetry.

## Consequences

- Positive: a default holds for the CLI, the web UI, and any other client of the API.
- Positive: a reader finds every key in one table, with when it holds and its topic.
- Positive: the settings of Claude Code, of GitHub, and of git change apart, in the file and in
  the dialog. A change of git's identity cannot give or withhold `gh`'s login.
- Positive: a collector named in the dialog gets data without a new start.
- Positive: the list says where each value comes from, so a variable that wins is no riddle.
- Negative / trade-offs: a new key that is no mere default costs a new ADR, since the table of an
  accepted ADR does not change.
- Negative / trade-offs: what `brood up <folder>` does depends on a file besides its options. With
  `logins.gh` `auto`, it depends on the folder's remotes too.
- Negative / trade-offs: JSON takes no comment.
- Negative / trade-offs: each key is a public interface, which a later version keeps or moves.
  `logins.default` is gone, unread. A user who set it sets `logins.claude` and `logins.gh` anew.
  An older Brood that reads the file after a newer one wrote it finds no `logins.default`, and
  gives each local folder the host's logins.
- Negative / trade-offs: two clients that change `logins.trusted` or `git.profiles` through the API
  at once can lose an entry, since each sends the whole object.
- Negative / trade-offs: the topic of a key is not its prefix. `logins.claude` belongs to Claude
  Code, `logins.gh` to GitHub, and `logins.trusted` to the Git sources. The table says it.
- Negative / trade-offs: the section *Git sources* and the section of git have near names. The
  first concerns Git URLs and their logins, the second the git configuration.
- Follow-ups: [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md) claims
  the settings `claude.*` in its *Applies to* and its clauses 2, 8, and 10. Since
  `claude.dataFolder` came, that wording takes in a key it does not decide. Clause 2 here reads it
  as `claude.telemetry*`. A later revision of that ADR narrows the wording.

## Enforcement

Each test below cites this ADR with a `Verifies:` marker.

- In `crates/brood-core/src/settings.rs`, the module `tests` cites it for each of its tests, among
  them:
  - `each_key_stands_with_its_built_in_value_and_its_topic`, which finds no `logins.default`;
  - `a_change_of_each_key_leaves_each_key_of_another_topic_as_it_was` and
    `a_value_of_claude_code_github_or_git_names_nothing_of_another_of_the_three`, for clause 11;
  - `the_file_is_in_the_users_configuration`,
    `a_change_makes_the_file_for_its_user_alone_and_nothing_before_does`, and
    `a_link_to_the_file_stays_one`, for clause 1;
  - `the_call_wins_over_the_file_and_the_file_over_the_built_in_value` and
    `a_variable_wins_over_the_file_and_is_named_without_its_secrets`, for clauses 3 and 7;
  - `a_fault_of_the_file_is_refused_by_its_name_and_the_key`,
    `a_profile_an_older_brood_wrote_is_a_value_not_allowed`, `a_change_not_allowed_changes_nothing`,
    and `an_unknown_key_is_kept_and_named`, for clause 6;
  - `the_logins_of_a_folder_are_two_keys_and_logins_default_is_unknown` and
    `gh_follows_a_github_remote_where_logins_gh_is_auto_and_never_for_a_git_url`;
  - `a_git_url_gets_nothing_that_protects_the_host_from_the_settings`, for clause 4;
  - `one_trusted_source_is_set_and_taken_off_beside_the_others`;
  - `git_profiles_are_set_whole_no_file_follows_and_one_in_use_stays`,
    `a_change_of_another_key_leaves_the_git_profiles_of_a_faulty_file_alone`, and
    `a_key_of_git_names_no_login_and_no_wrong_git_profile`;
  - `two_writers_lose_no_change`;
  - `a_workspace_gets_the_variables_of_the_telemetry_only_while_it_is_on`, with
    [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md).
- `a_default_folder_to_clone_into_leaves_a_url_in_the_volume_where_it_runs_there`, in
  `crates/brood-core/src/workspace.rs`.
- In `crates/brood-api/tests/api.rs`:
  - `the_settings_are_read_changed_and_hold_for_the_next_start`;
  - `git_profiles_are_patched_whole_and_one_in_use_is_answered_with_409`;
  - `the_next_container_gets_the_telemetrys_variables_once_it_is_on`;
  - `a_change_of_the_collector_holds_while_serve_runs` and
    `a_signal_or_the_protocol_changed_in_the_file_holds_within_seconds`, for clause 9;
  - `a_line_written_in_each_of_two_pauses_within_seconds_arrives_once`,
    `a_line_held_back_by_a_pause_arrives_once_a_second_pause_begins_before_it_is_read_again`,
    `a_line_the_engine_keeps_in_parts_across_a_pause_sends_each_part_once`, and
    `no_line_written_across_a_short_pause_arrives_twice`: a change of the settings loses no line of
    a Workspace's log.
- `no_export_begins_once_it_is_shut_down_and_each_pause_of_the_logs_is_known`, in
  `crates/brood-api/src/telemetry.rs`.
- `crates/brood-cli/tests/settings.rs` cites it as a whole, for clause 7. Its tests
  `the_logins_of_a_folder_are_set_apart_and_logins_default_is_unknown`,
  `a_source_is_trusted_and_taken_off_the_list`, and
  `git_profiles_are_set_whole_and_one_in_use_is_kept` cite it again.
- In `crates/brood-api/tests/page/mod.rs`:
  - `the_settings_show_each_topic_in_a_section_of_its_own_with_only_its_keys`, for clause 11;
  - `a_choice_is_a_menu_or_segments_of_the_page_and_sets_what_its_select_holds`;
  - `a_quick_second_click_in_the_settings_sends_what_it_shows`;
  - `a_reading_of_the_settings_leaves_a_field_the_user_is_typing_in`;
  - `the_section_of_git_adds_changes_and_removes_git_profiles_and_chooses_the_default`;
  - `the_folder_git_urls_are_cloned_into_is_chosen_among_the_hosts_folders`.

`the_handbook_names_every_command`, in `crates/brood-cli/tests/handbook.rs`, holds the handbook's
table of commands to `brood settings`.

**Not mechanically decidable:** that the table of clause 2 names every key, and the right topic for
each. No test compares it with the list of `brood-core`. A review compares them when a key comes or
goes.
