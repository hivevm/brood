# API-settings-hold-without-restart: Brood keeps the user's settings in one JSON file on the host, and a change holds without a new start of brood serve

- **Status:** ⚪ superseded by [API-settings-file-of-named-keys](API-settings-file-of-named-keys.md)
- **Date:** 2026-12-20
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood serve`, the file `brood/settings.json` in the host user's configuration, the settings dialog of the web UI
- **Supersedes:** [API-settings-name-trusted-urls](API-settings-name-trusted-urls.md)

## Context

G-37 asks that a setting changed by the CLI or in the UI hold for the next start by either.
`brood up` and the API's start run the same steps, and a UI has the API alone
([API-ui-through-local-http-api §1](API-ui-through-local-http-api.md)). So the user's defaults lie
in one file on the host that both read and write. A default gives no login to a Git URL, since a
setting made once and forgotten is no instruction for a repository started later.

On 2026-12-19 the maintainer asked for a list of trusted sources, whose Workspaces get the logins
that the list names ([SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md)).
Such an entry is not a default: it names the repository or its owner. A Git URL that no entry names
still gets no login (*Threats & Forbidden Actions*).

The list needs a place that the CLI and the API share, and that no repository can write. The file of
the settings is one.

Until now, `brood serve` read `telemetry.otlp` only as it started. A new container took up its own
telemetry at once, so its data arrived while that of `brood serve` did not. On 2026-12-20 the
maintainer asked that a change of the collector hold without a new start.

## Decision

We will keep the user's settings and trusted sources in one JSON file on the host. The CLI and the
API share it, and each change holds without a new start of `brood serve`.

1. **File.** It is `brood/settings.json` under `$XDG_CONFIG_HOME`, else under `~/.config`. Brood
   must write it whole, by a rename, under a lock, with the mode `0600`. Without the file, each
   setting has its built-in value, and Brood must not make the file before a setting changes.
2. **Settings.** These exist:

   | Key | Value | Built-in |
   |---|---|---|
   | `logins.default` | the default choice of logins for a local folder | `host` |
   | `logins.trusted` | an object of each trusted source and its choice of logins | `{}` |
   | `start.claude` | whether a start installs Claude Code | `true` |
   | `start.cloneInto` | the host folder a Git URL is cloned into, or `null` for the volume | `null` |
   | `telemetry.otlp` | the base URL of the collector `brood serve` sends to, or `null` | `null` |

   A further setting needs no ADR where it only gives a default to an option that exists.
3. **Precedence.** An option of the call wins over a variable, a variable over the file, and the
   file over the built-in value.
4. **No protection by default.** No setting may stand in for `--allow-host-command`,
   `--allow-host-ports`, or `--display`. No setting but `logins.trusted` may give a login to a Git
   URL, and it only as [SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md)
   says in its clauses 2 to 5.
5. **No secret.** No setting holds a token, a password, or a header of the collector.
6. **Faults.** A command that reads the file must refuse where it is no valid JSON or a value is
   not allowed. It must name the file and the key. Brood must keep a key it does not know, and name
   it once for each run.
7. **CLI.** `brood settings` lists each setting with its value and where the value comes from.
   `brood settings <key> <value>` sets one, and `brood settings --unset <key>` takes it back. For
   `logins.trusted`, the value is the whole object as JSON. `brood logins trust` and
   `brood logins untrust` change one entry under the lock of clause 1.
8. **API.** `GET /api/v1/settings` answers the same list. `PATCH /api/v1/settings` changes the keys
   it names, all or none, and refuses an unknown key or a value not allowed with status 400. It
   replaces `logins.trusted` as a whole.
9. **When it holds.** A start reads the file anew. `brood serve` must take up a change of
   `telemetry.otlp` within 10 seconds, whether the API, the CLI, or an editor made it.
   - It must end the export to the old collector as at its own end, and then send to the new one.
     With `null`, it sends nothing from then on.
   - Where `--otlp` or a variable names the collector, a change must have no effect on the export.
   - Where the file has a fault by then, `brood serve` must keep the export it has.
   - No request of the API may wait for the change, and no Session may end by it.
   - The followers of the logs must go on where they were. Where none ran, they begin as
     [OPS-telemetry-of-serve-and-workspaces §5](OPS-telemetry-of-serve-and-workspaces.md) says.
   - The API must no longer answer `waitsForServe`, since no setting waits.
10. **The browser's own.** What concerns one browser alone, such as its colours, stays in that
    browser's storage and out of the file and the API.

**Out of scope:**

- settings of one project or one Workspace, and settings read from a repository;
- settings shared between hosts or users;
- the look of the dialog and which of its sections exist.

## Latitude

None.

## Alternatives considered

- **Read `telemetry.otlp` as `brood serve` starts** — an earlier decision, with one export for each
  run. It did not stand: the user saw no data of Brood and no reason for it.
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
  the one file Brood keeps today.

## Consequences

- Positive: a default holds for the CLI, the web UI, and any other client of the API.
- Positive: a collector named in the dialog gets data without a new start.
- Negative / trade-offs: the export can change while `brood serve` runs, so each part that sends
  asks for the current one.
- Positive: the list says where each value comes from, so a variable that wins is no riddle.
- Negative / trade-offs: what `brood up <folder>` does depends on a file besides its options.
- Negative / trade-offs: JSON takes no comment.
- Negative / trade-offs: each key is a public interface, which a later version keeps or moves.
- Negative / trade-offs: two clients that change `logins.trusted` through the API at once can lose
  an entry, since each sends the whole object.
- Follow-ups: none.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- Unit tests of `brood-core` check the file's place and mode, the precedence, the faults, and a key
  that is not known. One writes from two threads and loses no change.
- A unit test starts a Git URL that no entry names, with every setting set. The request holds no
  protecting option and no login. With an entry that names it, the request holds that login and
  still no protecting option.
- A unit test refuses a `logins.trusted` with a wrong source, a wrong choice, or a profile that does
  not exist, without a change of the file.
- A test of the API in `crates/brood-api/tests/api.rs` reads and changes the settings, and refuses a
  wrong one without a change of the file.
- `crates/brood-cli/tests/handbook.rs` holds the handbook's table of commands to `brood settings`.
- A test of the API names a collector, changes it, and takes it back while `brood serve` runs. Each
  collector receives what came in its time, and every request in between is answered.
- A test changes the file beside the API and finds the new collector in use. With a faulty file, the
  old one stays. With `--otlp`, the change has no effect.
