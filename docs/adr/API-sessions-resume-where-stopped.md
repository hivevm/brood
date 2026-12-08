# API-sessions-resume-where-stopped: A Session resumes each client where its output stopped, and takes back the attach of a client that names itself

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood shell`, `brood exec`, `brood claude`, `brood sessions`, `brood attach`, and `brood kill`, and every UI

## Context

The Brood Server keeps running when its client goes
([API-server-relay-and-listen-ports §1](API-server-relay-and-listen-ports.md)). That alone keeps
nothing: a terminal or a process that belongs to the call that started it receives `SIGHUP` when
the call drops. The specification asks more of a Session:

- it keeps running when its client detaches or its Exec Tunnel ends, without a signal (G-12);
- a later client lists it and attaches to it again, and receives its output since the last
  attach, up to a bound (G-13);
- a client ends it by its id, without attaching (G-15);
- a client watches it without typing and without taking it over (G-16);
- a client whose tunnel breaks attaches to it again within 30 seconds, or detaches (G-17).

Forces:

- **Detach as `docker attach` does.** Every end of `brood` only detaches. The detach keys detach
  on purpose, Ctrl-P Ctrl-Q unless the user names others. Ctrl-C goes to the process in the
  Workspace as `SIGINT`.
- **What "without losing anything" can mean.** A full-screen program such as Claude Code redraws
  its screen on `SIGWINCH`, so its state comes back. Output of a shell or a headless run has no
  such redraw and needs a buffer of bounded size.
- **Where the output stopped.** A reattach that received the kept output again would show up to
  1 MiB twice. Only the server knows where its kept output starts in all of a Session's output.
- **The client's own old attach.** After a break, the server may still count the dead attach of
  the client's old tunnel as the writer. A reattach has to tell that attach apart from another
  client that took the Session over during the break, or it waits out all 30 seconds.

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

- **Sessions bound to their call** — a terminal or process ended with the call that started it,
  and received `SIGHUP` when the call dropped. G-12 rules that out.
- **One client attached at a time, and no other** — an earlier decision let one client attach,
  with a takeover, and no client watch. It ended no Session by its id, fixed the detach keys at
  Ctrl-P Ctrl-Q, and detached at once on a broken tunnel. G-15, G-16, and G-17 asked for each of
  these, so the next decision added watchers, the end by id, the user's detach keys, and the
  reattach.
- **A reattach that receives the kept output again, and waits out its own old attach** — that
  next decision resent the kept output on a reattach, which showed up to 1 MiB twice. It did
  not tell its own old attach from another client's, so it left after 30 seconds where its own
  old attach still wrote. This decision added `from`, `after`, and the identity.
- **Shared attach, as tmux shares a session** — every client sees and types at once. Two writers
  interleave, and the terminal's size has to fit the smallest. The maintainers chose one writer
  and a takeover.
- **Watchers that hold back the writer** — a stalled browser tab would stop the shell.
- **A terminal emulator in the Brood Server**, which sends the exact screen on attach — exact,
  but a heavy dependency in a static binary (Q-5). `SIGWINCH` redraws full-screen programs, and
  the kept output covers the rest.
- **Output to a file in the Workspace, unbounded** — keeps everything, at the cost of a disk that
  fills while an agent runs for hours.
- **Exited Sessions kept until a user discards them** — a list that grows without bound. Removal
  after one client confirmed the exit loses nothing a user saw.
- **Ctrl-C detaches** — leaves no key that interrupts a headless run, which every terminal user
  expects from Ctrl-C.
- **Reattach without a bound** — `brood` would hang on a Workspace that is gone. The maintainer
  chose 30 seconds.
- **Reattach by the server** — the server cannot reach the client; only the client can open a new
  tunnel.
- **A reattach takes over any writer** — it pushes out a client that took the Session over during
  the break. The review of PR #35 found this.
- **The server drops a dead attach sooner, by a keepalive** — the relay of a broken tunnel may
  live for minutes, as over `ssh://`. A keepalive shortens the wait, and the user still waits.
- **The client skips bytes it has already shown** — it cannot know where the kept output starts
  once more than 1 MiB came. Only the server knows.

## Sources / Prior art

- `docker container attach`, the detach keys, `--detach-keys`, and their format —
  <https://docs.docker.com/reference/cli/docker/container/attach/>.
- dtach, its redraw method `winch` on attach — <https://man.archlinux.org/man/dtach.1.en>.
- tmux, sessions shared by several clients, and read-only clients (`attach -r`) —
  <https://github.com/tmux/tmux/wiki/Getting-Started>,
  <https://man.openbsd.org/tmux.1#attach-session>.
- tty_ioctl(4), `TIOCSWINSZ` and `SIGWINCH` —
  <https://man7.org/linux/man-pages/man4/tty_ioctl.4.html>.
- mosh, which resumes a session after a broken connection from where its client stood —
  <https://mosh.org/mosh-paper.pdf>.

## Consequences

- Positive:
  - Nothing a user starts dies with `brood`. CLI and UI attach to the same Session.
  - A team member watches an agent work without taking its terminal.
  - A hung Session ends without an attach.
  - A short network break costs no detach and shows nothing twice. A client whose old attach
    still counts gets its Session back at once.
- Negative / trade-offs:
  - Output older than the last 1 MiB of a Session is gone when nobody was attached.
  - A shell's screen comes back as its kept bytes, not as it stood.
  - A first detach key reaches a shell only after the next key, as with `docker attach`.
  - Sessions nobody attaches to again live until their process exits or the server restarts.
  - The server keeps a list of watchers per Session, and drops a slow one.
  - A watcher of a terminal sees it at the writer's size.
  - During a reattach, output waits in the kept output, up to 1 MiB.
  - Two runs of `brood` on one host have two identities; each takes back only its own attach.
- Follow-ups: Sessions in a dispatching agent's own workflow.

## Enforcement

Tests cite this ADR with a `Verifies:` marker.

The tests of the Sessions, in the pattern of the Handshake, join client and Brood Server in one
process (`crates/brood-client/tests/sessions.rs`, `crates/brood-server/src/sessions.rs`,
`crates/brood-server/src/process.rs`). They check:
- a dropped connection sends no signal, and the Session runs on;
- an attach receives the kept output, at most the last 1 MiB, and sets its size with `SIGWINCH`;
- a second client takes the Session over, and the first is told;
- a watcher sees the output and cannot type;
- a slow watcher loses its attach, with its status, while the writer goes on;
- every client receives the exit, and an exit no client confirmed stays for the next attach;
- the end by id;
- the list's count of watchers;
- `from` and `after`, a client that attached late included;
- a reattach that takes back its own attach, and one that takes back no other's.

The tests of the CLI's loops (`crates/brood-cli/src/session.rs`) check:
- the detach keys of `--detach-keys` and `BROOD_DETACH_KEYS`;
- the reattach after a broken tunnel, the output that comes once, and the detach after 30 seconds
  without one.

The tests of the local API (`crates/brood-api/tests/api.rs`) list Sessions and attach to them
over a WebSocket, as a UI does. The engine tests of `crates/brood-cli/tests/exec_tunnel.rs` detach
from a shell in a real container and attach again, and watch a Session while `brood kill` ends
it.
