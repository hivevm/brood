# Ticket: the export of telemetry lives in its module, and a pause neither loses nor doubles a line

## What to build

The export of `brood serve`'s telemetry is split between `crates/brood-api/src/telemetry.rs` and
`crates/brood-api/src/lib.rs`, whose `count_for_export`, `follow_the_setting`,
`follow_for_export`, `follow_until_quiet`, `follow_workspace`, `follow_log`, `follow_sessions`,
`Claim`, `send_process`, and `SessionLines` follow the Workspaces for it.

The design revision of 2026-12-22 found this split reworked after review:

- 21dce9a ("serve ends in time with a collector from the settings") reworks c311dc9, after the
  finding of hand-off f10ecb3 that `brood serve` took 7 s to end.
- e2bbd0d ("a Session that runs over a pause of the export is sent after it") reworks c311dc9.
- dcb8235 reworks 5be82f2.
- Hand-off f10ecb3 names what stays open: where the collector is taken back twice within seconds,
  the log lines of the first pause are lost, and lines around a short pause can arrive twice.

The module `telemetry` holds the whole export, the following of the Workspaces included, behind
one interface that `lib.rs` starts and ends. A pause of the export, a change of the collector, and
two changes within seconds each send every log line once.

## Acceptance criteria

- [ ] Given a Workspace whose log writes a line during each of two pauses of the export within
      seconds, when the export resumes, then the collector receives each line exactly once. The
      test fails before the fix.
- [ ] Given a Workspace whose log writes lines across a short pause, when the export resumes, then
      no line arrives twice.
- [ ] Given the change, when `lib.rs` is read, then it holds no function that follows a Workspace
      for the export, and the existing telemetry tests pass unchanged.

## Read first

- Touches: `crates/brood-api/src/lib.rs` (lines of the export, about 320 to 675),
  `crates/brood-api/src/telemetry.rs`, `crates/brood-api/tests/api.rs` (the telemetry tests)
- `docs/adr/OPS-telemetry-to-one-collector.md`, `docs/adr/OPS-telemetry-export-status-shown.md`,
  [API-settings-hold-without-restart §9](../../adr/API-settings-hold-without-restart.md)

## Blocked by

- None (can start immediately)

## Mode

unattended, under NUC-large-work-is-planned §10: the behaviour is decided by the criteria above,
no decision of the human is open, and the session stops and hands off after two attempts at the
first criterion that leave it red, or once the move breaks a telemetry test it cannot explain.
