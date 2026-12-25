# Ticket: the rules of a mount from the host run in one place and one order

## What to build

The rules for a mount from the host are checked by each module at its own point: `socket.rs`,
`home.rs` (twice), `host_access.rs` (twice), `claude.rs`, `workspace.rs`, and the Features' mounts
in `brood-devcontainer`. Each picks its inputs. No ADR says where or in what order they run.

One step of `brood-core` gathers a start's mounts from every source, the Features' and the
logins' included, and runs every rule over them in one order, for each source of a start. Each
rule keeps its ADR and its refusal.

Evidence: three deleted backlog entries (the Features' mounts that skipped the host path rules;
the clones' check skipped with the host's logins; the checks of a copy and a login's mount that no
source reached), 51578bed, 92a2f4ae, and the refactor 7d810d1c.

## Acceptance criteria

- [ ] Given each refusal of a mount from the host, when a start of each source meets it, then it is
      refused as today, by the tests as they stand.
- [ ] Given a Feature's mount and a login's mount, when a start runs, then every rule judges them,
      and Brood's own mounts pass by SEC-home-reached-by-named-folders §4, by a test per rule.
- [ ] Given the step, when the change lands, then no other module calls a rule of a mount from the
      host.

## Read first

- Touches: `crates/brood-core/src/home.rs`, `crates/brood-core/src/host_access.rs`,
  `crates/brood-core/src/socket.rs`, `crates/brood-core/src/claude.rs`,
  `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/features.rs`, and the Features'
  mounts of `crates/brood-devcontainer/src/feature.rs`
- SEC-home-reached-by-named-folders, SEC-engine-socket-kept-out, SEC-host-access-asked-each-start,
  SEC-selinux-off-and-no-relabel, API-definition-subset-grown-by-adrs §11; `docs/CONVENTIONS.md`,
  *A start option or refusal has a test per source*; the backlog entry
  `docs/backlog/checks-of-a-start-read-the-folder-unbounded.md`, which touches the same checks

## Blocked by

- docs/plan/one-place-per-concept/12-one-path-module-by-the-kernels-rule.md

## Mode

with the human: the rules of security move, and the human decides whether the backlog entry on
unbounded reads goes with it.
