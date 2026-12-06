# Spec: Sessions that outlive the client, and Workspaces the user removes

## Problem

A developer starts Claude Code in a Workspace on a ticket that runs for an hour, then closes the
laptop, or stops `brood serve`. The Workspace's container keeps running, but the Brood Server
ends with its Exec Tunnel and sends `SIGHUP` to every terminal and process it started. Claude
Code's work stops halfway, a build in a shell dies, and the output of a headless run is gone. A
later `brood` finds the Workspace, but nothing that ran in it.

A developer who is done with a Workspace has no command to remove it. They reach for the engine's
CLI and the container's id.

## Solution

The developer stops `brood` whenever they like. Every terminal, Claude Code session, and process
in each Workspace keeps running. Later, `brood sessions` lists them, and `brood attach <id>`, or a
click in the UI, brings one back: its recent output, its screen redrawn, and its input as before.
Ctrl-P Ctrl-Q detaches on purpose. A second client that attaches takes the Session over.

When `brood` itself was upgraded and the server in the Workspace speaks another protocol, `brood`
says so, names the Sessions that would end, and replaces the server only on the developer's
command.

`brood rm <name>`, or a button in the UI, removes a Workspace's container with its Sessions. The
clone stays, so `brood up` brings the Workspace back. Where Sessions run, Brood asks first.

## Existing behaviour

- The Brood Server lives as long as the exec that started it, and serves one connection on its
  standard streams. The tests of `brood-server` and the Exec Tunnel pin this, among them the test
  that finds no listening socket in the container (Q-5). The tracer bullet rewrites them to the new
  measure of Q-5.
- A terminal or a process belongs to its call. When the call drops, the server sends `SIGHUP` to
  its process group. The tests of the terminal and of files and processes, in the pattern of the
  Handshake, pin this. Brood's own steps after a start, the lifecycle commands and the install of
  Claude Code, keep this behaviour as a bound process.
- `brood exec` and `brood claude -p` end with the status of their command. They keep doing so
  while attached. Ctrl-C now reaches the command as `SIGINT` instead of ending `brood`.
- `brood ls`, `brood serve`, and `brood forward` find running Workspaces by their labels and do
  not change. Forwards end with `brood` as before and come back with the next `brood serve` or
  `brood forward`.
- The type `Session` of `brood-client` names a connection. It takes another name, so that
  Session means one concept, as the glossary has it.
- Nothing removes a Workspace yet. Brood removes only its helper containers.

## Goals served

- G-14, G-15, G-16.
- G-2, G-6, G-7, G-8, and G-12, whose terminals, processes, and UI become Sessions.
- Q-1 and Q-5, whose measure changes; Q-3 for each of several tunnels at once.

## User stories

1. As a developer, I want my terminals and Claude Code sessions to keep running when I stop
   `brood`, so that closing my laptop loses no work.
2. As a developer, I want to list the Sessions of a Workspace with their command and state, so
   that I find the one I left.
3. As a developer, I want to attach to a Session and see what it printed while I was away, so that
   I know where it stands.
4. As a developer, I want Claude Code's screen redrawn when I attach, so that I continue as if I
   had never left.
5. As a developer, I want Ctrl-P Ctrl-Q to detach from a terminal, so that I leave it running on
   purpose.
6. As a developer, I want Ctrl-C to interrupt a headless run, as in any terminal, so that a wrong
   command stops.
7. As a developer, I want the exit status of a headless run that ended while I was away, so that I
   know whether it worked.
8. As a developer, I want to open in the UI a Session I started in the CLI, and the other way
   round, so that I switch tools without losing it.
9. As a developer, I want to be told when another client took my Session over, so that I do not
   type into nothing.
10. As a developer, I want a clear message when my upgraded `brood` meets an older server with
    Sessions, so that I decide when to end them.
11. As a developer, I want `brood rm <name>` to remove a Workspace, and Brood to ask first when
    Sessions run in it, so that I clean up without losing work by accident.
12. As a developer, I want the clone of a removed Workspace kept, so that unpushed work survives
    and `brood up` brings it back.

## Implementation decisions

- The Brood Server runs as a process of its own per Workspace, started by a detached exec, and
  listens on a Unix socket in a directory of the remote user. Each Exec Tunnel runs the same
  binary as a relay to that socket. The Handshake reports the server's process id and its number
  of Sessions.
- A protocol mismatch with a running server names both versions and the Sessions, and points to
  `brood restart-server [<name>]`, which ends them and starts the placed server.
- Every terminal and process a user starts is a Session with an id, a buffer of its last 1 MiB of
  output, and an exit status kept until one client received it. One client at a time is attached.
- New calls list the Sessions and attach to one. The calls that start a terminal or a process
  report the Session's id first, and take a flag for a bound process, which Brood's own steps
  use.
- `brood sessions` and `brood attach <id>` join the CLI. `brood shell`, `brood claude`, and
  `brood exec` start a Session and attach to it.
- The local API lists the Sessions of a Workspace and attaches a WebSocket to one. The web UI
  shows them beside each Workspace.
- `brood rm <name> [--force]` and an endpoint of the local API remove a Workspace's container. A
  removal with running Sessions asks on a terminal, and is refused without `--force` elsewhere.
  The API's removal asks for the confirmation as a parameter.

## Testing decisions

- The pattern of the Handshake, client and Brood Server in one process joined by an in-memory
  stream, covers the Sessions: takeover, kept output, exit status, no signal on a drop. The
  server's listener takes a stream from either the socket or the duplex, so the tests need no
  socket.
- The CLI's detach keys are a pure function over input bytes, unit tested.
- Integration tests in `brood-cli`, marked `#[ignore]` and run by the job `integration`, cover the
  real engine: the server outliving a tunnel, a shell reattached, `brood rm`. The Podman workflow
  runs the tracer bullet's test, since Podman tracks a detached exec of its own.
- The tests of the local API cover its new endpoints with a fake Backend, as today.

## Out of scope

- Several clients attached at once, and clients that only watch.
- Ending a running Session by its id.
- Forwards or open connections that outlive `brood` on the host.
- Keeping Sessions across a restart of the container or across a protocol change.
- Stopping a Workspace without removing it, and removing a clone or a derived image.
- A setting for the detach keys.

## ADR impact

Binding: the ADRs in force on `crates/`, above all ARC-crates-with-local-api,
SEC-brood-places-its-server, API-ports-forwarded-through-tunnel, API-ui-through-local-http-api,
ARC-start-steps-in-one-place, ARC-workspaces-recorded-as-container-labels,
OPS-agents-work-tickets-in-parallel, OPS-engine-tests-in-ci-alone, and
OPS-server-linked-static-musl.

New, proposed with this plan and implemented by its tickets:

- API-server-outlives-its-tunnel, which supersedes API-grpc-over-exec-tunnel. Its tests move the
  citations of the old ADR when the maintainers accept it.
- API-sessions-outlive-their-client.

`brood rm` needs no ADR: it removes through the Backend, which
API-devcontainer-json-subset-with-features leaves to it, and keeps the clone, as
ARC-git-urls-cloned-by-helper leaves its removal out.
