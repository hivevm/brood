# Ticket: Run arguments of the named list, and tmpfs options

## What to build

`brood up` reads `runArgs` and applies five flags, each in the form `--flag=value` or as two
elements: `--add-host`, `--network host`, `--pids-limit`, `--hostname`, and `--tmpfs` with `mode`
and `size`. It refuses every other flag, network, and tmpfs option by name. A Workspace on the
host's network starts, and `brood up` and the API's start name it in a phase of their own. A
mount of type `tmpfs` in `mounts` takes `tmpfs-mode` and `tmpfs-size`.

## Acceptance criteria

- [ ] Given `--add-host=host.docker.internal:host-gateway`, when the Workspace starts, then its
  `/etc/hosts` names `host.docker.internal`.
- [ ] Given `--hostname HiveVM`, as two elements, then the container's hostname is `HiveVM`.
- [ ] Given `--pids-limit=8192`, then the container is created with that limit.
- [ ] Given `--tmpfs /tmp:mode=1777`, then `/tmp` is a tmpfs of that mode.
- [ ] Given `--network=host`, then the Workspace runs on the host's network, and `brood up` names
  it in a phase.
- [ ] Given `--privileged`, `--network=bridge`, or `--tmpfs /tmp:noexec`, when `brood up` runs,
  then it is refused by name before any call to the engine.
- [ ] Given `type=tmpfs,target=/tmp,tmpfs-mode=1777` in `mounts`, then `/tmp` has that mode; given
  `tmpfs-mode` on a bind mount, then it is refused by name.
- [ ] Given a variable such as `${localEnv:NAME}` in a run argument, then it is substituted.

## Read first

- Touches: `crates/brood-devcontainer/src/lib.rs`, `crates/brood-devcontainer/src/mount.rs`,
  `crates/brood-core/src/lib.rs`, `crates/brood-core/src/docker.rs`,
  `crates/brood-core/src/fake.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-cli/tests/workspaces.rs`, `README.md`, `docs/ARCHITECTURE.md`
- API-run-args-from-named-list; API-devcontainer-json-subset-with-features, clauses 4 and 5;
  API-forwards-held-by-daemon, clause 5.
- G-23 and Q-1 of the specification.
- The maintainer accepted API-run-args-from-named-list on 2026-12-07. Its status flips in a
  commit of ADRs only, with the maintainer, on the branch that lands the first test citing it.
- Golden path: the reading of `mounts` in `mount.rs`, and its tests.
- Seam: unit tests of `brood-devcontainer`; the fake Backend's container specification; one
  engine test in CI that reads the hosts file, the hostname, and the tmpfs's mode.

## Blocked by

- None (can start immediately), once the plan has merged.

## Mode

unattended:

- Decided by test: the unit tests decide the reading, each refusal, and the container's fields;
  the engine test confirms them in CI.
- Isolated: the reading of two properties and the fields of the container's creation; a wrong
  result costs one revert.
- Outside the parts OPS-agents-work-tickets-in-parallel keeps with the maintainer in its clause
  6, and under its cap.
- Noticed and undone: a red check or engine test in CI, reverted by its commit; the tests above
  prove it right.
- Stop: after three attempts at a criterion that stays red, or a flag the engine's API cannot
  express as the ADR says, the session leaves its state here and hands off.
