# API-workspace-stop-keeps-container: Brood stops a Workspace and keeps its container, from the CLI, the API, and the web UI

- **Status:** 🟢 accepted
- **Date:** 2026-12-17
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the Workspace endpoints of the API, and the web UI

## Context

A Workspace runs on after `brood serve` ends, by design: its Brood Server holds its Sessions
(G-18). `brood rm` removes the container, and with it everything installed in it by hand (G-16).
A maintainer who only wants the CPU and the memory back needs a stop that keeps both (G-14).

On 2026-12-17 the maintainer asked for a command that stops a Workspace, and for a button in the web
UI. `brood up` starts a stopped container again.

Forces:

- **A stop ends every Session.** G-14 and G-16 ask first where Sessions run, since a stop loses the
  same running work as a removal.
- **The Sessions of some Workspaces cannot be listed.** The Brood Server of a paused container
  does not answer, and one that hangs does not either. One that is gone took its Sessions with it:
  Brood starts a new one, which lists none.
- **The Backend's stop exists** for foreign containers
  ([API-foreign-containers-started-stopped-removed §2](API-foreign-containers-started-stopped-removed.md)).
- **A start from the UI carries no permission.** A Git URL's `initializeCommand` and host ports
  need a flag of `brood up`, which the user gives after reading the definition.
- **The guard stands once.** The question whether Sessions run is asked by `ending` of
  `brood-core` for the CLI and the API alike
  ([ARC-start-removal-steps-shared §4](ARC-start-removal-steps-shared.md)).

## Decision

We will let a user stop a Workspace so that its container, its files, and its volumes stay.

1. **Command.** `brood stop <name>` stops the container of that Workspace. `brood up` starts it
   again.
2. **Endpoint.** `POST /api/v1/workspaces/{name}/stop` does the same and answers once the engine
   is done. An unknown Workspace is answered with `404`, and an engine that fails with `502`.
3. **Asking.** Where Sessions run, the command must ask on a terminal and refuse elsewhere. The
   API must answer `409` with the Sessions and stop nothing. The web UI must ask.
4. **Sessions that cannot be listed.** A Workspace can be paused. Its Brood Server can fail to
   answer within a set time, and the engine can fail while Brood asks. In each case the command
   must refuse. The API must answer `409` with no Session, and the web UI must ask. Each says why
   none is listed.
5. **Force.** `--force`, and `?force=true`, stop the Workspace without asking.
6. **Same for the removal.** `brood rm` and the API's removal of a Workspace follow clauses 3 to 5.
7. **Not running.** Stopping a Workspace that does not run succeeds and changes nothing. One that
   the engine is restarting has no Session, so it is stopped without asking.
8. **Start in the UI.** The web UI offers to start a stopped Workspace. That start names the
   Workspace's source and the logins of its container, and gives no permission. One that needs a
   permission is refused as any start without it, and the container stays. A Workspace whose source
   is a folder of the host starts as that folder does, though it was cloned from a Git URL
   ([SEC-lifecycle-and-host-commands §4](SEC-lifecycle-and-host-commands.md)).

**Out of scope:**

- pausing a Workspace, and continuing a paused one;
- stopping several Workspaces at once, or one that nobody used for a time;
- keeping Sessions across a stop.

## Latitude

None.

## Alternatives considered

- **Leaving it to `docker stop`** — no interface to keep. The user looks up the container's name,
  and nothing asks about the Sessions that end.
- **Stopping every Workspace when `brood serve` ends** — nothing would look left behind. It would
  end Sessions that G-18 keeps.
- **Stopping without a question** — nothing is lost for good on disk. A build or an agent at work
  is.
- **Stopping a paused Workspace at once** — its Sessions stand still. They are still there, and
  their work ends with the stop.
- **The UI's start giving the permissions of the last start** — nothing would be refused. It would
  run a command of the definition on the host that the user never read in its current form.

## Sources / Prior art

Known and not opened again for this record:

- `docker stop`, `docker compose stop`, and `docker start`, whose split of stop and removal this
  decision follows.
- VS Code Dev Containers, whose `shutdownAction` stops a container and keeps it.

## Consequences

- Positive: a user frees the CPU and memory of a Workspace and keeps what was installed in it.
- Positive: the stop and the removal ask in the same way, in the CLI, the API, and the UI.
- Negative / trade-offs: a client that removed a paused Workspace without `force` gets `409`.
- Negative / trade-offs: the UI cannot start a Git URL's Workspace that has an
  `initializeCommand`. The user runs `brood up` for it.
- The quality goals stay as they are. Q-1 is untouched, since no Workspace reaches more than
  before.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- `a_stop_refuses_while_sessions_run_or_cannot_be_listed_and_keeps_the_container`, in
  `crates/brood-api/tests/api.rs`, stops a Workspace with a Session only with `force` and finds
  its container kept. It covers one that is paused, stopped, or unknown, and one whose Brood
  Server stays silent.
- `stop_stops_a_running_workspace_alone_and_keeps_its_container`, in
  `crates/brood-core/src/workspace.rs`, stops a running Workspace alone and finds its container
  kept.
- The engine tests of `crates/brood-cli/tests/git_sources.rs` find `brood stop` refused without a
  terminal while a Session runs.

**Not mechanically decidable:** the web UI's part of clauses 3, 4, and 8. No test of the page in
`crates/brood-api/tests/page/` covers them yet, so the review of each change to the web UI checks
them.
