# Ticket: a rebuild is its own path, and a start's request holds what the caller asked alone

## What to build

`workspace::Request` (`crates/brood-core/src/workspace.rs`) grew from 4 fields at the last revision
to 15. It mixes three kinds of thing:

- what the caller asked: `logins`, `host_command`, `allow_host_command`, `allowed`, `display`,
  `with_claude`, `with_gh`;
- what the settings fill in: `default_logins`, `trusted`, `clones_in`, `telemetry`,
  `collector_port`, `into_is_default`;
- the mode of a rebuild: `rebuild: Option<Rebuild>`;
- a permission of the CLI alone: `allow_host_ports`.

`crates/brood-core/src/rebuild.rs` holds about 50 lines before its tests. It works out where the
source came from and calls `start` with `Request.rebuild` set, so the rebuild's own behaviour runs
as branches inside `plan_source`, `up_with`, `create`, and `build`.

The design revision of 2026-12-22 found this path reworked more than any other of `brood-core`:
5eddd37, b21930f, 92b058a, and 9968910 each rework ea366b4, the rebuild of #92, whose hand-off
c860c85 took five rounds of review.

A rebuild is a function of its own that reuses the steps of a start, not a flag inside them. The
request of a start holds what the caller asked; what the settings fill in comes in as a value of its
own, made by `settings`.

It waits for ticket 06, since both move how a rebuild reads its container, and for ticket 02,
since both change the start request of the API.

## Acceptance criteria

- [ ] Given the change, when the suite runs, then every test of the rebuild and the start passes
      unchanged, `crates/brood-cli/tests/workspaces.rs` and `git_sources.rs` included, and the
      engine tests pass in CI.
- [ ] Given the change, when `Request` is read, then it has no field for a rebuild and none that the
      settings fill in.
- [ ] Given a rebuild refused for its Definition or its build, when it ends, then the old container
      stays as it was, as G-38 says, decided by the existing tests.

## Read first

- Touches: `crates/brood-core/src/workspace.rs` (`Request`, `Plan`, `start`, `plan_source`,
  `up_with`, `create`), `crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/settings.rs`
  (`Asked`, `Start`), `crates/brood-cli/src/main.rs`, `crates/brood-api/src/lib.rs` (the start and
  rebuild requests)
- `docs/adr/API-workspace-rebuilt-from-its-definition.md`,
  `docs/adr/ARC-start-steps-in-one-place.md`
- [`AGENTS.md` §5](../../../AGENTS.md#5-quality-bar--definition-of-done): a rewrite is done when
  the old suite passes against the new implementation

## Blocked by

- docs/plan/revision-2026-12-22/02-a-refused-start-names-its-kind.md
- docs/plan/revision-2026-12-22/06-one-rule-tells-a-git-urls-container.md

## Mode

with the human: the start and the rebuild decide what reaches the host, and the engine tests run in
CI alone.
