# Ticket: propose one ADR for telemetry and its settings, superseding three

## What to build

The design revision of 2026-12-22 read the accepted ADRs on telemetry against the system. Three
have grown into one decision, and one of them no longer says what the code does:

- API-settings-hold-without-restart §2 says "These exist" and lists five keys; `brood-core`'s
  settings hold fifteen, `start.gh`, `telemetry.*`, and `claude.*` among them.
- [API-settings-hold-without-restart §9](../../adr/API-settings-hold-without-restart.md) says
  `brood serve` takes up a change of `telemetry.otlp` alone, while
  [OPS-telemetry-to-one-collector §3](../../adr/OPS-telemetry-to-one-collector.md) and the code
  take up every key of telemetry. The same clause still cites a superseded ADR on telemetry.
- OPS-telemetry-to-one-collector cites the ADR that API-settings-hold-without-restart superseded,
  three times.
- OPS-telemetry-export-status-shown decides the status of the same export.

The set says in one sentence: `brood serve` and every new Workspace send to one collector, named by
flag, variable, or setting; a change of the settings moves it while serve runs, and the UI shows for
each signal whether the export arrives.

A `proposed` ADR states that decision whole, through the skill `propose-adr`, and supersedes
OPS-telemetry-to-one-collector and OPS-telemetry-export-status-shown. It decides with the human
whether it supersedes API-settings-hold-without-restart too, or whether a second ADR restates the
settings and their keys.

## Acceptance criteria

- [ ] Given the three ADRs and the code, when the ticket closes, then a `proposed` ADR names every
      key of telemetry the settings hold and when each holds, and cites no superseded ADR.
- [ ] Given the proposal, when `scripts/check-all.sh` runs, then the index of the record and every
      citation of the ADRs it would supersede pass.
- [ ] Given ticket 01 of this revision, when both are worked, then the wording of G-30, G-37, and
      G-39 and the proposal say the same.

## Read first

- Touches: `docs/adr/` (a new ADR, the index)
- `docs/adr/OPS-telemetry-to-one-collector.md`, `docs/adr/OPS-telemetry-export-status-shown.md`,
  `docs/adr/API-settings-hold-without-restart.md`, `crates/brood-core/src/settings.rs`,
  `crates/brood-api/src/telemetry.rs`
- The skill `propose-adr`;
  [NUC-adrs-are-named-by-category §4](../../adr/NUC-adrs-are-named-by-category.md)

## Blocked by

- None (can start immediately)

## Mode

with the human: a proposed ADR is accepted by the human alone.
