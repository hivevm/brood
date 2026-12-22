# Ticket: the specification says what the settings of telemetry and logins do since 0.8.0

## What to build

The design revision of 2026-12-22 read the criteria the tests cite against the system. Four no
longer say what their tests decide, after the settings by program (#99) and one collector (#101):

- **G-39** names "the collector's address for containers", the settings `telemetry.workspaces.*`
  that #101 removed; `crates/brood-core/src/settings.rs` now reports them as unknown. Draft: "When
  telemetry is on, each new container shall get the variables by which its software, Claude Code
  included, sends to the same collector as `brood serve`, a collector on the host's loopback
  included. Otherwise it shall get none of them."
- **G-37** says a setting holds "for the next start", but
  `a_change_of_the_collector_holds_while_serve_runs` in `crates/brood-api/tests/api.rs` cites it
  for a change that holds while `brood serve` runs. Draft: add "A change of the telemetry settings
  shall hold for a running `brood serve` within seconds."
- **G-30** says nothing of the change taken up while serve runs, nor of the status of the export
  that the settings show. Draft: "When `brood serve` names a collector, by its flag, a variable,
  or the settings, it shall send its own and its Workspaces' metrics, logs, and traces to it over
  OTLP, take up a change of the settings while it runs, show whether each signal arrives, and serve
  on without an error while the collector is out of reach."
- **G-34** reads as one source for both logins. Draft: "from the host or from a profile, a source
  for each program, as the user chooses in the settings or at the start".

The specification is the human's. The session drafts the change with the human, names the accepted
ADRs it moves, and lands only what the human accepts.

## Acceptance criteria

- [ ] Given the drafts above, when the human has decided each, then `docs/SPECIFICATION.md` holds
      the accepted wording and nothing else changed in it.
- [ ] Given a changed criterion, when `scripts/check-all.sh` runs, then every `Verifies:` marker
      that cites it still names a test that decides the new wording, or the ticket names the test
      it adds.
- [ ] Given an accepted ADR whose decision the new wording moves, such as
      API-settings-hold-without-restart §2 and §9 or OPS-telemetry-export-status-shown, when the
      ticket closes, then its hand-off names each such ADR for tickets 09 and 10 of this revision,
      which propose the ADRs that supersede them.

## Read first

- Touches: `docs/SPECIFICATION.md` (G-30, G-34, G-37, G-39)
- `docs/adr/OPS-telemetry-to-one-collector.md`, `docs/adr/OPS-telemetry-export-status-shown.md`,
  `docs/adr/API-settings-hold-without-restart.md`, `docs/adr/SEC-logins-sourced-per-program.md`
- `grep -rn "G-30\|G-34\|G-37\|G-39" crates` for the tests that cite them
- [NUC-documents-are-fixed §2](../../adr/NUC-documents-are-fixed.md)

## Blocked by

- None (can start immediately)

## Mode

with the human: the specification is the human's (NUC-documents-are-fixed §2).
