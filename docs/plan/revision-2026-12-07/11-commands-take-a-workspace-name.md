# Ticket: Every command that acts in a container takes a Workspace's name

## What to build

A user names a Workspace by its name wherever `brood` acts in its container. Today four commands
take a Workspace's name first and a container otherwise, through `workspace::container_of` of
`brood-core`: `brood forward`, `brood stats`, `brood task`, and `brood launch`. Eight take a
container's name or id alone, through `workspace::resolve`, called from `target` and
`session::connect`: `brood ping`, `brood restart-server`, `brood shell`, `brood exec`,
`brood claude`, `brood sessions`, `brood attach`, and `brood kill`. So `brood shell hello` fails
where `brood forward hello` works. The help of `task` and `launch` still names a container alone.

Each such command takes the argument as a Workspace's name first, and as a container's name or id
otherwise, by one resolution in `brood-core`. Without an argument, each still acts as it does
today: the eight and `task` and `launch` on the current Workspace, as
ARC-workspaces-recorded-as-container-labels §6 decides, and `brood stats` on every running
Workspace. The help of each argument and the handbook's chapter 3 say so.

Evidence, from the design revision of `user-handbook`:

- The review of the handbook found three must-fix items. Two were examples that named a Workspace
  where a container is taken, and that ran `brood claude` with no current Workspace. The rework is
  9a5b68d.
- The old README made the same slip, `brood exec brood -- …`, as the hand-off of that pull
  request names. It left the change of behaviour for a later ticket, and none was filed.
- The call-site pattern "`container_of` when given, else `target` or `resolve`" is written three
  times, in `forward`, `runnables_of`, and `stats`, beside the resolution of the eight that does
  not take a name.

## Acceptance criteria

- [ ] Given a running Workspace `hello`, when a user runs `brood shell hello`, `brood exec hello --
      true`, or any other command of the list above with `hello`, then it acts in `hello`'s
      container.
- [ ] Given a container's name or id that names no Workspace, when a user gives it to one of these
      commands, then it acts as before.
- [ ] Given no argument, when one of these commands runs, then it acts as before: on the current
      Workspace, or failing with the message that names `brood use`; `brood stats` shows every
      running Workspace.
- [ ] Given the source, when the tests run, then one function of `brood-core` resolves the
      argument for every command, tested through the fake `Backend`.
- [ ] Given the handbook, when the tests run, then its chapter 3 says that every such command takes
      a Workspace's name, and names `brood stats`, `brood task`, and `brood launch` among them.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-cli/src/main.rs`,
  `crates/brood-cli/src/session.rs`, `crates/brood-cli/tests/handbook.rs`, `docs/HANDBOOK.md`,
  `docs/ARCHITECTURE.md`
- `workspace::resolve` and `workspace::container_of` in `crates/brood-core/src/workspace.rs`;
  `target`, `forward`, `runnables_of`, and `stats` in `crates/brood-cli/src/main.rs`; `connect` in
  `crates/brood-cli/src/session.rs`.
- ARC-workspaces-recorded-as-container-labels §5 and §6; G-5 and G-6 of the specification.
- The handbook's *Find and choose Workspaces*.

## Blocked by

- None (can start immediately)

## Mode

with the human: it changes what an argument of eight commands means. A container whose name equals
another Workspace's name would then reach the Workspace, and the maintainer decides whether that
holds.

Decided by the maintainer on 2026-12-07: a Workspace's name first, then a container's name or id.
A container whose name equals another Workspace's name reaches the Workspace.
