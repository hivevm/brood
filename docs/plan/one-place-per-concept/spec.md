# Spec: one place per concept

## Problem

A user who starts, rebuilds, or removes a Workspace by the CLI and by the UI expects the same
outcome from both. Today each of the two puts together the steps before a start and the steps of a
removal itself, and the two copies have drifted. The page cannot allow a Git URL's host ports,
which the CLI can. A conflict of two choices of logins is refused by one and settled silently by
the other. A removal fails differently in each.

The same pattern runs through `brood-core`. The host's folders from `HOME` and the XDG variables
are worked out in about nine places by rules that differ. Two path rules disagree on a `..` after
a symbolic link. The rules for a mount from the host run per check, each at its own point. The
labels a Workspace is recorded by are written and read in eight modules. Each such copy has cost
fixes in more than one place, review rounds, and backlog entries. A fix made in one copy and missed
in another is a defect the user meets, and a review cannot see the copy it is not shown.

The start of a Workspace is held in two long functions whose order lives in loose state, and the
kind of a source in two flags. Six fixes in the history were orders of steps inside them.

## Solution

The user gets the same start, rebuild, and removal from the CLI and the UI, since both call one
function of `brood-core` for each. A mount source is judged where the host resolves it, so the
home's rule holds for a path through a link. Each concept of the record, the host's folders, the
paths, the mounts, and the labels, stands in one module, so that a later change is made once.

Three suspected defects are verified first, since each could change what the later tickets build.

## Existing behaviour

- What must stay: every outcome of a start, a rebuild, a removal, a start preview, and a listing,
  by the CLI and by the API, except the drifts that a ticket names and the human decides. The
  suites of `brood-core`, `brood-api` (the API and page tests), and `brood-cli` pin it, and the
  engine tests in CI pin what crosses a real engine.
- A ticket that moves logic runs the old tests unchanged against the new place. A test it changes
  names why.
- The drifts between the two UIs are each decided by the human in the ticket that removes them:
  the API's missing host ports, the conflict of two choices of logins, the telemetry collector of a
  start, the pin of a host command, whether Claude Code is installed at a start, how a failed
  removal of data answers, and where a removal of data finds the settings file.
- The tickets 01 to 04 of revision-2026-12-25 are taken up here as tickets 07, 10, 15, and 16, and
  this plan deletes them.
- Nothing is migrated: the labels and volumes on existing containers stay as they are.

## Goals served

- G-14, G-37, and G-38 name the CLI and the UI alike, and both must hold alike. G-3, G-4, and
  G-41 hold for a start by either.
- No criterion names the home; SEC-host-paths-as-kernel-resolves decides it, and the home's rule
  judges the path the engine binds.
- The rest serves no criterion directly. It is the simplicity of
  [`AGENTS.md` §1](../../../AGENTS.md#1-principles), asked for by the maintainer, with the cost the
  architecture review of 2026-12-25 found.

## User stories

1. As a user, I want a Workspace removed in the UI to leave the same things behind as one removed
   by `brood rm`, so that I can trust either.
2. As a user, I want the UI to offer what the CLI offers at a start, such as allowing a Git URL's
   host ports, or to say why it does not.
3. As a user, I want a mount that runs through a link into my home to be refused, so that a
   Definition cannot reach my home by a path that looks like the Workspace's folder.
4. As a user, I want a chat's output exported to the collector even when the page that started it
   closes.
5. As a maintainer, I want a fix of a start option, a removal, a path, a mount rule, or a label made
   in one place, so that no copy is missed.
6. As a maintainer, I want the start's steps in functions small enough to read whole, so that an
   order of steps can be reviewed.

## Implementation decisions

- `brood-core` holds the steps before a start, from the asked options to the call of a start or a
  rebuild, and the steps of a removal with its data, the guard of running Sessions included. The CLI
  and the API keep only parsing and output. This extends ARC-start-steps-in-one-place and needs a
  `proposed` ADR first (ticket 04).
- One path module of `brood-core` resolves a host path as the kernel does: links first, then `..`.
  The home's rule, a clone target, and the start preview use it. This needs a `proposed` ADR first
  (ticket 05), after ticket 01 has shown what the engines bind.
- One module writes and reads every label of a Workspace's record. One type holds every choice the
  record keeps. The list of Workspaces and the API read through it. This needs a `proposed` ADR or
  a revision of ARC-workspaces-recorded-as-container-labels, which ARC-record-labels-in-one-module
  superseded, first (ticket 06).
- The host's folders from `HOME` and the XDG variables are worked out once, by the rule of
  SEC-host-paths-as-kernel-resolves §2. A relative variable counts as unset everywhere.
- The rules for a mount from the host run in one place and one order for each source.
- A Workspace's own volumes, of git and of Claude Code's data, share one module, parameterised by
  kind.
- The kind of a source is one type with three cases: a local folder, a Git URL cloned into a host
  folder, and a Git URL cloned into the volume.
- The phases of a start live in a module of their own, so that no module a start calls takes its
  phases from the module that calls it.
- The start's two long functions are split into named steps that each return what the next needs.
- The export watches a Session by one function that leaves its exit, and its claim is released
  whatever ends the watch.
- The page reads Claude Code's control requests and its answer to `initialize` in the script of
  the chat's protocol alone.

## Testing decisions

- The seams stay: the fake `Backend` for `brood-core`, the API tests over the HTTP API, the page
  tests in the headless browser, and the engine tests in CI.
- Each move runs the existing tests first and unchanged.
- Ticket 01 is an engine test, ignored by default and run by the integration check, since only an
  engine shows what it binds. The Dev Container has none, so it is decided in CI.
- A new single function gets its tests at its own seam. A test of each UI shows that it calls it,
  as the tests of the steps after a start show.

## Out of scope

- The `Backend` trait's size, its missing ADR citations, and the second fake of the API tests.
- The public surface of the crates beyond what a ticket moves.
- The daemon's forwards in `brood-api`, and the role of `brood-api` for the CLI beyond the steps
  this spec moves.
- The helper of the tests' waits and the check against a bare sleep: tickets 05 and 06 of
  revision-2026-12-25.
- The backlog entry on the checks of a start that read the folder unbounded. Ticket 13 touches the
  same checks and names it to the human.
- Any change of what a start, a rebuild, or a removal does for the user, except the drifts the
  human decides, and ticket 21, which the maintainer added on 2026-12-25 from a backlog entry.

## ADR impact

- Binding: ARC-crates-with-local-api, ARC-start-steps-in-one-place,
  ARC-record-labels-in-one-module, ARC-workspace-paths-and-clone-targets,
  ARC-backends-open-to-new-operations, SEC-host-paths-as-kernel-resolves,
  SEC-host-access-asked-each-start, SEC-git-config-in-a-volume, OPS-claude-data-kept-per-workspace,
  SEC-logins-host-or-none, SEC-host-ports-allowed-per-start, API-chat-on-one-open-claude,
  OPS-one-collector-shown-per-signal, API-ui-through-local-http-api, and the `NUC-` ADRs of the
  base. Each ticket's session reads them by the binding-ADRs sensor.
- New `proposed` ADRs before the implementation they bind:
  - the steps before a start and of a removal in `brood-core` (ticket 04);
  - one rule for a host path, as the kernel resolves it (ticket 05);
  - one module for the labels of a Workspace's record (ticket 06).
- No ADR decides how `brood-core` is split into modules. The other moves update
  `docs/ARCHITECTURE.md` alone.
