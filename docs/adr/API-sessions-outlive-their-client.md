# API-sessions-outlive-their-client: Every terminal and process is a Session of the Brood Server, which one client at a time attaches to and detaches from

- **Status:** ⚪ superseded by [API-sessions-with-watchers](API-sessions-with-watchers.md)
- **Date:** 2026-12-06
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-proto/`, `crates/brood-server/`, `crates/brood-client/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood shell`, `brood exec`, `brood claude`, `brood sessions`, and `brood attach`, and every UI

## Context

[API-server-outlives-its-tunnel](API-server-outlives-its-tunnel.md) keeps the Brood Server
running when its client goes. That alone keeps nothing: today a terminal or a process belongs to
the call that started it, and the server sends `SIGHUP` when the call drops. G-12 and G-13 ask
that every terminal, Claude Code session, and process survive, and that a later client attach
to it again without losing anything.

The maintainers decided on 2026-12-06:

- **One client at a time.** A new attach takes over. The earlier client is detached and told so.
- **Detach as `docker attach` does.** Every end of `brood` only detaches. Ctrl-P Ctrl-Q detaches
  on purpose. Ctrl-C goes to the process in the Workspace as `SIGINT`.
- **Upgrade.** A running server of another protocol is named, and replaced only on the user's
  command (clause 9 of the ADR above).

What "without losing anything" can mean has a limit. A full-screen program such as Claude Code
redraws its screen on `SIGWINCH`, so its state comes back. Output of a shell or a headless run
has no such redraw and needs a buffer.

## Decision

We will hold each terminal and process as a Session that one client at a time attaches to.

1. **Session.** Each call that starts a terminal or a process must start a Session. The Brood
   Server must give it an id unique within the server, and report the id first.
2. **Lifetime.** A Session must outlive its call.
   - The Brood Server must send no signal to a Session's process when its client detaches, or
     when its Exec Tunnel ends.
   - A call may start a process bound to it, as Brood's own steps after a start do. A bound process
     is no Session, and its call's end sends it `SIGHUP`, as before.
3. **Attach.** A client must attach to a Session by its id.
   - One client at a time is attached.
   - An attach to an attached Session must detach the earlier client first. The Brood Server must
     tell that client that another client took the Session over.
4. **Output.** The Brood Server must keep the last 1 MiB of output of each Session.
   - On each attach, it must send what it kept, then the output as it comes.
   - On each attach to a terminal, it must set the client's size. It must then send `SIGWINCH` to
     the terminal's foreground process group, so that a full-screen program redraws.
5. **Input and signals.** An attached client may send input, a resize, and a signal. The Brood
   Server must deliver a signal to the Session's process group.
6. **Exit.** A Session whose process exited must keep its output and its exit status.
   - The Brood Server must remove it once an attached client has received both.
   - A Session whose process exits while a client is attached is removed so at once.
7. **List.** A call must list the Sessions of the Brood Server. Each entry gives:
   - the id, the kind, terminal or process, and the command;
   - the start time, and whether a client is attached;
   - the state, running or exited with its status.
8. **CLI.** `brood shell`, `brood exec`, and `brood claude` must start a Session and attach to it.
   - `brood sessions` must list the Sessions of the current Workspace. `brood attach <id>` must
     attach to one.
   - In a terminal Session, the key sequence Ctrl-P Ctrl-Q must detach. Ctrl-P followed by any
     other key must reach the Session as both keys.
   - Every other end of `brood` must detach: a signal to it, its closed terminal, or a lost tunnel.
   - On a detach, `brood` must print the Session's id and the command that attaches to it.
   - `brood exec` and `brood claude -p` must send `SIGINT` to the Session on Ctrl-C.
   - After a detach, `brood` must end with a status of its own, never the Session's.
9. **UI.** A UI must list the Sessions of each Workspace, attach to one, and start one, through
   the local API ([API-ui-through-local-http-api](API-ui-through-local-http-api.md)). Closing its
   view must detach.

**Out of scope:**

- several clients attached at once, and clients that only watch;
- a command that ends a running Session by its id, beyond a signal from an attached client;
- a setting for the detach keys;
- the screen of a terminal as a terminal emulator would hold it.

## Latitude

None.

## Alternatives considered

- **Shared attach, as tmux does** — every client sees and types at once. It needs one size for
  several terminals and lets two writers interleave. The maintainers chose a takeover.
- **One writer and many readers** — more state for a case nobody named.
- **A terminal emulator in the Brood Server**, which sends the exact screen on attach — exact,
  but a heavy dependency in a static binary (Q-5). `SIGWINCH` redraws full-screen programs, and
  the buffer covers the rest.
- **Output to a file in the Workspace, unbounded** — keeps everything, at the cost of a disk that
  fills while an agent runs for hours.
- **Exited Sessions kept until a user discards them** — a list that grows without bound. Removal
  after one client received the exit status loses nothing a user saw.
- **Ctrl-C detaches** — leaves no key that interrupts a headless run, which every terminal user
  expects from Ctrl-C.

## Sources / Prior art

- `docker container attach`, the detach keys Ctrl-P Ctrl-Q —
  <https://docs.docker.com/reference/cli/docker/container/attach/>.
- dtach, its redraw method `winch` on attach — <https://man.archlinux.org/man/dtach.1.en>.
- tmux, sessions shared by several clients — <https://github.com/tmux/tmux/wiki/Getting-Started>.
- tty_ioctl(4), `TIOCSWINSZ` and `SIGWINCH` —
  <https://man7.org/linux/man-pages/man4/tty_ioctl.4.html>.

## Consequences

- Positive: nothing a user starts dies with `brood`. CLI and UI attach to the same Session one
  after the other.
- Negative / trade-offs:
  - Output older than the last 1 MiB of a Session is gone when nobody was attached.
  - A shell's screen comes back as its buffered bytes, not as it stood.
  - Ctrl-P reaches a shell only after the next key, as with `docker attach`.
  - Sessions nobody attaches to again live until their process exits or the server restarts.
  - The client type `Session` of `brood-client`, which names a connection, has to take another
    name, so that one term means one concept.
- Follow-ups: ending a Session by its id; Sessions in a dispatching agent's own workflow.

## Enforcement

Tests in the pattern of the Handshake join client and Brood Server in one process. They check
clauses 2 to 7: a Session survives a dropped connection without a signal. A second client takes it
over, and the first is told. An attach receives the kept output, and an exited Session's status
reaches one client before it is removed. A test of the CLI's key handling checks the detach keys
of clause 8. An integration test detaches from a shell in a real container, attaches again, and
reads what ran in between. Each cites this ADR with a `Verifies:` marker.
