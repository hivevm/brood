# API-settings-kept-in-one-file: Brood keeps the user's settings in one JSON file on the host, which the CLI and the API read and write

- **Status:** ⚪ superseded by API-settings-name-trusted-urls
- **Date:** 2026-12-17
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the file `brood/settings.json` in the host user's configuration, the settings dialog of the web UI

## Context

Brood has no settings. A user repeats `--no-claude`, `--into`, or `--otlp` at each call, or sets a
variable before it. The web UI keeps what a browser alone needs, such as folded groups, in the
browser's storage. The CLI cannot read that, and another browser starts without it.

On 2026-12-17 the maintainer asked for a settings page in the web UI (G-10). The login profiles of
[SEC-logins-chosen-by-profile](SEC-logins-chosen-by-profile.md) need a default too, which holds for
the CLI and the UI alike.

Forces:

- **One answer for both.** `brood up` and the API's start run the same steps. A default that held
  for one of them alone would give one source two kinds of Workspace.
- **A UI has the API alone**
  ([API-ui-through-local-http-api §1](API-ui-through-local-http-api.md)).
- **Protections.** A Git URL runs nothing on the host, and gets no login, port, or display, without
  the user's instruction (*Threats & Forbidden Actions*). A setting made once and forgotten is no
  instruction for a repository started later.
- **No new dependency.** `serde_json` is in the build. No crate for another format is.

## Decision

We will keep the user's settings in one JSON file on the host, which the CLI and the API read and
write.

1. **File.** It is `brood/settings.json` under `$XDG_CONFIG_HOME`, else under `~/.config`. Brood
   must write it whole, by a rename, under a lock, with the mode `0600`. Without the file, each
   setting has its built-in value, and Brood must not make the file before a setting changes.
2. **Settings.** These exist at first:

   | Key | Value | Built-in |
   |---|---|---|
   | `logins.default` | the default choice of logins for a local folder | `host` |
   | `start.claude` | whether a start installs Claude Code | `true` |
   | `start.cloneInto` | the host folder a Git URL is cloned into, or `null` for the volume | `null` |
   | `telemetry.otlp` | the base URL of the collector `brood serve` sends to, or `null` | `null` |

   A further setting needs no ADR where it only gives a default to an option that exists.
3. **Precedence.** An option of the call wins over a variable, a variable over the file, and the
   file over the built-in value.
4. **No protection by default.** No setting may stand in for `--allow-host-command`,
   `--share-logins`, `--allow-host-ports`, or `--display`. None may give a login to a Git URL.
5. **No secret.** No setting holds a token, a password, or a header of the collector.
6. **Faults.** A command that reads the file must refuse where it is no valid JSON or a value is
   not allowed. It must name the file and the key. Brood must keep a key it does not know, and name
   it once for each run.
7. **CLI.** `brood settings` lists each setting with its value and where the value comes from.
   `brood settings <key> <value>` sets one, and `brood settings --unset <key>` takes it back.
8. **API.** `GET /api/v1/settings` answers the same list. `PATCH /api/v1/settings` changes the keys
   it names, all or none, and refuses an unknown key or a value not allowed with status 400.
9. **When it holds.** A start reads the file anew. `brood serve` reads `telemetry.otlp` as it
   starts, and the API must say that a change waits for the next start.
10. **The browser's own.** What concerns one browser alone, such as its colours, stays in that
    browser's storage and out of the file and the API.

**Out of scope:**

- settings of one project or one Workspace, and settings read from a repository;
- settings shared between hosts or users;
- the look of the dialog and which of its sections exist.

## Latitude

None.

## Alternatives considered

- **The browser's storage for all** — nothing on the host to keep, but the CLI does not see it, and
  each browser has its own.
- **Variables alone** — the CLI reads them at no cost. The web UI cannot set them, and a
  `brood serve` that runs does not see a change.
- **TOML or YAML** — kinder to write by hand, and a new dependency for a file that `brood settings`
  and the UI write.
- **A file for each setting, as for the current Workspace** — no format at all, but no change of
  several settings at once and no one place to look at.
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
- Positive: the list says where each value comes from, so a variable that wins is no riddle.
- Negative / trade-offs: what `brood up <folder>` does depends on a file besides its options.
- Negative / trade-offs: JSON takes no comment.
- Negative / trade-offs: each key is a public interface, which a later version keeps or moves.
- Follow-ups: none.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- Unit tests of `brood-core` check the file's place and mode, the precedence, the faults, and a key
  that is not known. One writes from two threads and loses no change.
- A unit test starts a Git URL with every setting set. The request holds no protecting option and no
  login.
- A test of the API in `crates/brood-api/tests/api.rs` reads and changes the settings, and refuses a
  wrong one without a change of the file.
- `crates/brood-cli/tests/handbook.rs` holds the handbook's table of commands to `brood settings`.
