# API-sessions-with-watchers: A Session has one client that writes and any number that watch, ends by its id, and survives a broken tunnel

- **Status:** ⚪ superseded by [API-sessions-resume-where-stopped](API-sessions-resume-where-stopped.md)
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood shell`, `brood exec`, `brood claude`, `brood sessions`, `brood attach`, and `brood kill`, and every UI
- **Supersedes:** [API-sessions-outlive-their-client](API-sessions-outlive-their-client.md)

## Context

[API-sessions-outlive-their-client](API-sessions-outlive-their-client.md) holds each terminal and
process as a Session that one client at a time attaches to. It left four things out, which the
maintainer asked for on 2026-12-06 (G-15, G-16, G-17):

- **Watchers.** Several clients see one Session. The maintainer chose one client that writes and
  any number that watch. An attach that writes still takes the Session over from the client that
  wrote before.
- **Ending a Session by its id**, without attaching to it.
- **Detach keys of the user's choice**, as `docker attach` offers them.
- **A broken tunnel.** Today it detaches at once. The maintainer chose that the client attaches
  again for up to 30 seconds before it detaches.

The rest of that ADR stands as it is.

## Decision

We will let one client write to a Session and any number watch it, end it by its id, and reattach
a broken tunnel.

1. **Session.** Each call that starts a terminal or a process must start a Session. The Brood
   Server must give it an id unique within the server, and report the id first.
2. **Lifetime.** A Session must outlive its call.
   - The Brood Server must send no signal to a Session's process when a client detaches, or when
     its Exec Tunnel ends.
   - A call may start a process bound to it, as Brood's own steps after a start do. A bound process
     is no Session, and its call's end sends it `SIGHUP`, as before.
3. **Attach.** A client must attach to a Session by its id, to write or to watch.
   - One client at a time writes. An attach to write must detach the client that wrote before.
     The Brood Server must tell that client that another client took the Session over.
   - Any number of clients may watch. A watcher receives the output as a writer does. It sends no
     input, no resize, and no signal, and takes nothing over.
4. **Output.** The Brood Server must keep the last 1 MiB of output of each Session.
   - On each attach, it must send what it kept, then the output as it comes.
   - On each attach to write to a terminal, it must set the client's size. It must then send
     `SIGWINCH` to the terminal's foreground process group, so that a full-screen program redraws.
   - A watcher that reads slower than the Session writes must lose its attach, never hold back
     the writer.
5. **Input and signals.** The client that writes may send input, a resize, and a signal. The
   Brood Server must deliver a signal to the Session's process group.
6. **Exit.** A Session whose process exited must keep its output and its exit status.
   - Every client attached receives the exit.
   - The Brood Server must remove the Session once a client confirmed that it received the exit.
7. **End by id.** A call must send a signal to a Session's process group by its id, without an
   attach. `SIGTERM` is the default.
8. **List.** A call must list the Sessions of the Brood Server. Each entry gives:
   - the id, the kind, terminal or process, and the command;
   - the start time, whether a client writes, and how many watch;
   - the state, running or exited with its status.
9. **CLI.**
   - `brood shell`, `brood exec`, and `brood claude` must start a Session and attach to it to
     write.
   - `brood sessions` must list the Sessions of the current Workspace.
   - `brood attach <id>` must attach to one to write; `brood attach --watch <id>` to watch.
   - `brood kill <id> [--signal <name>]` must end one by clause 7.
   - In a terminal Session, the detach keys must detach. They are Ctrl-P Ctrl-Q unless
     `--detach-keys` or the variable `BROOD_DETACH_KEYS` names others, in the form `docker`
     reads: `ctrl-<letter>` and single characters, joined by commas. A first detach key followed
     by any other key must reach the Session as both keys.
   - A signal to `brood` or its closed terminal must detach.
   - A broken tunnel must not detach at once. `brood` must attach to the same Session again,
     with a growing pause, for up to 30 seconds, and say so. It detaches after that.
   - On a detach, `brood` must print the Session's id and the command that attaches to it.
   - `brood exec` and `brood claude -p` must send `SIGINT` to the Session on Ctrl-C.
   - After a detach, `brood` must end with a status of its own, never the Session's.
10. **UI.** A UI must do these things through the local API
    ([API-ui-through-local-http-api](API-ui-through-local-http-api.md)):
    - list the Sessions of each Workspace;
    - attach to one to write or to watch;
    - end one by its id;
    - start one.

    Closing its view must detach.

**Out of scope:**

- several clients that write at once;
- the screen of a terminal as a terminal emulator would hold it.

## Latitude

None.

## Alternatives considered

- **API-sessions-outlive-their-client as it stands** — no watcher, no end by id, no choice of
  keys, and a broken tunnel detaches at once.
- **All clients write, as tmux shares a session** — two writers interleave, and the terminal's
  size has to fit the smallest. The maintainer chose one writer.
- **Watchers that hold back the writer** — a stalled browser tab would stop the shell.
- **Reattach without a bound** — `brood` would hang on a Workspace that is gone. The maintainer
  chose 30 seconds.
- **Reattach by the server** — the server cannot reach the client; only the client can open a new
  tunnel.

## Sources / Prior art

- `docker container attach`, `--detach-keys` and its format —
  <https://docs.docker.com/reference/cli/docker/container/attach/>.
- tmux, read-only clients (`attach -r`) — <https://man.openbsd.org/tmux.1#attach-session>.
- The sources of API-sessions-outlive-their-client.

## Consequences

- Positive: a team member watches an agent work without taking its terminal; a hung Session ends
  without attaching to it; a short network break costs no detach.
- Negative / trade-offs:
  - The server keeps a list of watchers per Session, and drops a slow one.
  - A watcher of a terminal sees it at the writer's size.
  - During a reattach, output waits in the kept output, up to 1 MiB.
- Follow-ups: none.

## Enforcement

The tests of the Sessions, in the pattern of the Handshake, cite this ADR with a `Verifies:`
marker. They check:
- a watcher sees the output and cannot type;
- a slow watcher loses its attach while the writer goes on;
- every client receives the exit;
- the end by id;
- the list's count of watchers.

The tests of the CLI's loops check:
- the detach keys of `--detach-keys` and `BROOD_DETACH_KEYS`;
- the reattach after a broken tunnel, and the detach after 30 seconds without one.

An engine test watches a Session and ends it by `brood kill`.
