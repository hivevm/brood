# API-sessions-resume-where-stopped: A Session resumes each client where its output stopped, and takes back the attach of a client that names itself

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood shell`, `brood exec`, `brood claude`, `brood sessions`, `brood attach`, and `brood kill`, and every UI
- **Supersedes:** [API-sessions-with-watchers](API-sessions-with-watchers.md)

## Context

[API-sessions-with-watchers](API-sessions-with-watchers.md) lets one client write to a Session
and any number watch it. A broken tunnel attaches again for up to 30 seconds (G-17). Its
implementation in PR #35 went past it in two ways, which the design revision of 2026-12-07 found:

- **Where the output stopped.** A reattach that received the kept output again would show up to
  1 MiB twice. The server now says where in all of a Session's output the bytes it sends start,
  `from`. The attach names how far the client got, `after`. The ADR says neither.
- **The client's own old attach.** The server may still count the dead attach of a broken tunnel
  as the writer. A reattach cannot tell it from another client that took the Session over. It
  waits all 30 seconds, then leaves, and the user attaches by hand. G-17 exists to prevent that.

On 2026-12-07 the maintainer chose an identity of the client in each attach to write. A reattach
with the same identity takes back its own old attach at once. Another client is never taken over
by a reattach.

The rest of API-sessions-with-watchers stands as it is, and this ADR restates it.

## Decision

We will resume each attach where its client's output stopped, and let a reattach take back only
the attach of its own client.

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
   - An attach to write may name the client by an identity. `brood` chooses one per run, and a UI
     one per view.
   - Any number of clients may watch. A watcher receives the output as a writer does. It sends no
     input, no resize, and no signal, and takes nothing over.
4. **Output.** The Brood Server must keep the last 1 MiB of output of each Session.
   - On each attach, it must send where in all the Session's output the bytes that follow start,
     `from`. It must send `from` again wherever the kept output dropped bytes before they went
     out.
   - An attach may name, in `after`, where in all the output its client's output ends. The server
     must then leave out the kept output before it.
   - It must send what it kept, then the output as it comes.
   - On each attach to write to a terminal, it must set the client's size. It must then send
     `SIGWINCH` to the terminal's foreground process group, so that a full-screen program redraws.
   - A watcher that reads slower than the Session writes must lose its attach, never hold back
     the writer. Its call must end with a status that says so.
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
   - A reattach must name the output it had in `after`, and its identity.
   - Where the attach that writes has the same identity, the reattach takes it back at once.
   - Where another identity writes, the reattach takes nothing back. It waits, and leaves after
     30 seconds as taken over.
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
- the screen of a terminal as a terminal emulator would hold it;
- an identity that proves who the client is: it tells a client's own attaches apart, and guards
  nothing.

## Latitude

None.

## Alternatives considered

- **API-sessions-with-watchers as it stands** — a reattach shows kept output twice, and leaves
  after 30 seconds where its own old attach still writes.
- **A reattach takes over any writer** — it pushes out a client that took the Session over during
  the break. The review of PR #35 found this.
- **The server drops a dead attach sooner, by a keepalive** — the relay of a broken tunnel may
  live for minutes, as over `ssh://`. A keepalive shortens the wait, and the user still waits.
- **The client skips bytes it has already shown** — it cannot know where the kept output starts
  once more than 1 MiB came. Only the server knows.

## Sources / Prior art

- `docker container attach`, `--detach-keys` and its format —
  <https://docs.docker.com/reference/cli/docker/container/attach/>.
- tmux, read-only clients (`attach -r`) — <https://man.openbsd.org/tmux.1#attach-session>.
- mosh, which resumes a session after a broken connection from where its client stood —
  <https://mosh.org/mosh-paper.pdf>.
- The sources of API-sessions-with-watchers.

## Consequences

- Positive: a short network break costs no detach and shows nothing twice. A client whose old
  attach still counts gets its Session back at once.
- Negative / trade-offs:
  - The server keeps a list of watchers per Session, and drops a slow one.
  - A watcher of a terminal sees it at the writer's size.
  - During a reattach, output waits in the kept output, up to 1 MiB.
  - Two runs of `brood` on one host have two identities; each takes back only its own attach.
- Follow-ups: none.

## Enforcement

The tests of the Sessions, in the pattern of the Handshake, cite this ADR with a `Verifies:`
marker. They check:
- a watcher sees the output and cannot type;
- a slow watcher loses its attach, with its status, while the writer goes on;
- every client receives the exit;
- the end by id;
- the list's count of watchers;
- `from` and `after`, a client that attached late included;
- a reattach that takes back its own attach, and one that takes back no other's.

The tests of the CLI's loops check:
- the detach keys of `--detach-keys` and `BROOD_DETACH_KEYS`;
- the reattach after a broken tunnel, the output that comes once, and the detach after 30 seconds
  without one.

An engine test watches a Session and ends it by `brood kill`.
