# Specification — Brood

> The **specification** of this project: the problem it solves, where it is going, and what has to
> be true for it to have succeeded, written in the vocabulary of [`GLOSSARY.md`](GLOSSARY.md). It
> is the **constitution**: every Architecture Decision Record in [`adr/`](adr/) derives from it and
> must not contradict it
> ([NUC-decisions-are-proposed-then-accepted §7](adr/NUC-decisions-are-proposed-then-accepted.md)).

## Problem

Teams that build software with coding agents work in Dev Containers, one per repository, as
[NUC](https://github.com/hivevm/nuc) prescribes. To work several tickets at once, they need one
container per ticket, each isolated from the others. Without Brood, a team member opens one VS Code
window per container, clones a repository or creates a worktree by hand, and attaches to each
container to start a terminal or Claude Code. No other tool they use starts, lists, switches
between, and drives these containers from one place:

- the `devcontainer` CLI starts a container and stops there;
- VS Code drives one container per window;
- neither runs a headless agent in a container on behalf of a dispatching session.

NUC's harness for parallel tickets, the `work-tickets` skill, needs exactly this: a container per
ticket, driven without a human at each one, that still keeps the host's container daemon out of the
container ([NUC-container-hides-host-daemon §2](adr/NUC-container-hides-host-daemon.md)). NUC itself
ships no tool for it. How much the cost weighs for teams other than the maintainer's own is an
assumption below, not yet evidence.

## Mission

Let a team, and the agents it dispatches, run many Dev Containers side by side and drive each one,
and the coding agents inside it, from one CLI and UI.

## Vision

A team member, or a dispatching agent, opens Brood, sees every Workspace, and moves between them as
easily as between tabs: a terminal, the files, and the running agent. Starting a Workspace is one
command or one form. A conversation with an agent goes on where the user is, in the UI, in a
terminal, or on another device.

The same model runs on a laptop with Docker, Podman, or Kiri, and later on a remote host and on
Kubernetes, without changing how a team works.

## Strategy

Brood reads `devcontainer.json` itself and starts the container through the Docker API, without
Node.js and without another implementation of the Dev Container specification. It interprets a
subset, Features from an OCI registry included, accepts by name the few properties an ADR lists as
not acted on, and refuses the rest by name; the subset grows with need.

It places a small Brood Server into each Workspace and drives it over gRPC through an Exec Tunnel.
Terminals, files, processes and their Sessions, agents, tasks and launch configurations, and
forwards in both directions run over that tunnel. What the engine knows itself, such as the state
and the use of a container, Brood asks the engine.

`brood serve` offers all of it through one local API, and every UI is a client of that API alone. An
agent runs as its own program in the Workspace, and Brood shows what it says without a model or a
protocol of its own. What a Workspace gets of the host, such as logins, ports, or the display, the
user decides, by an option, a setting, or the Definition of a local folder. Each new capability
grows as one tracer-bullet slice.

## Goals / Success Criteria

Acceptance criteria a test can decide, where it helps in the form *When <trigger>, the system
shall <response>*. Each starts with a bold `G-n`, which a test cites with `Verifies: G-n`. Until
that test exists the criterion is pending work, and the traceability check lists it
([NUC-decisions-cite-tests §5](adr/NUC-decisions-cite-tests.md)). Identifiers are never reused.
Only a normalization renumbers them
([NUC-decisions-cite-tests §1](adr/NUC-decisions-cite-tests.md)).

1. **G-1** — When a user runs `brood ping <container>` against a running Dev Container, the system
   shall place a Brood Server in it, complete the Handshake, and print the server version, the
   operating system, and the user the server runs as.
2. **G-2** — When the Brood Server speaks another protocol version than the client, the client shall
   abort before any other call with a message that names both versions.
3. **G-3** — When Brood places or starts the Brood Server of a version, the system shall remove the
   folders of other builds under `/opt/brood/` that no running Brood Server uses and that arrived
   more than ten minutes before.
4. **G-4** — When a client asks a Brood Server to read, write, or list a file, or to start, watch,
   or stop a process, the server shall do so in its Workspace and report the result.
5. **G-5** — When a user runs `brood up <source>` with a local folder, or starts one in the UI, the
   system shall start its Dev Container, as Brood interprets its `devcontainer.json`, as a Workspace
   and report its name.
6. **G-6** — When a user runs `brood up <source>` with a Git URL, or starts one in the UI, the
   system shall clone the repository into a subfolder of the volume `dc-projects`, or of a host
   folder the user names at the start or in the settings, and start it as a Workspace.
7. **G-7** — When the source is a Dev Container without NUC, the system shall start it as a
   Workspace, place its Brood Server, and drive it and Claude Code in it all the same.
8. **G-8** — When several Workspaces are up, `brood ls` shall list each with its name, source, and
   state, and `brood use <name>` shall make one the current Workspace for later commands.
9. **G-9** — When a `devcontainer.json` uses a property or a run argument Brood does not interpret,
   `brood up` shall refuse to start it and name each such one. One an accepted ADR lists as accepted
   and not acted on shall start, and `brood up` shall name it. So shall a mount of the engine's
   socket, which Brood leaves out.
10. **G-10** — When a `devcontainer.json` builds its image from a Dockerfile, names Features, or
    names run arguments an accepted ADR lists, `brood up` shall build the image, install the
    Features into it, start later Workspaces from it while what it is built from is unchanged, and
    start the container with those arguments.
11. **G-11** — When a `devcontainer.json` names lifecycle commands, `brood up` shall run
    `initializeCommand` on the host before the container is created or started, for a Git URL only
    when the user allows it, `onCreateCommand` and `postCreateCommand` once per container, and
    `postStartCommand` on each start, and report the output of each as it comes.
12. **G-12** — When the run arguments of a `devcontainer.json` limit memory or CPUs, the system
    shall start the container under those limits. When its `hostRequirements` ask for more CPUs or
    memory than the engine offers, `brood up` shall name the shortfall and start the Workspace.
13. **G-13** — When `remoteEnv` names `${containerEnv:<name>}`, the processes the Brood Server
    starts shall see the value of that variable in the container's environment, or its default.
14. **G-14** — When a user runs `brood stop <name>` or stops a Workspace in the UI, the system shall
    stop its container with every Session and keep the container. Where Sessions run, it shall ask
    first on a terminal or in the UI, and refuse elsewhere, unless the user passes `--force`.
15. **G-15** — When a user runs `brood rebuild <name>` or rebuilds a Workspace in the UI, the system
    shall replace its container with a new one of its Definition as it is now, and keep its source.
    It shall keep the choices the Workspace was started with, its logins, display, git
    configuration, and Claude Code's data, unless the user names another at the rebuild. Where the
    Definition is refused or the build fails, the old container shall stay as it was. Where Sessions
    run, it shall ask first on a terminal or in the UI, and refuse elsewhere, unless the user passes
    `--force`.
16. **G-16** — When a user runs `brood rm <name>` or removes a Workspace in the UI, the system shall
    remove its container with every Session and keep its clone. Where Sessions run, it shall ask
    first on a terminal or in the UI, and refuse elsewhere, unless the user passes `--force`.
17. **G-17** — When a user runs `brood shell`, the system shall open an interactive terminal in the
    current Workspace through its Brood Server.
18. **G-18** — When a client detaches from a Session, or its Exec Tunnel ends, the system shall keep
    the Session's terminal or process running in its Workspace and send it no signal.
19. **G-19** — When a user runs `brood sessions`, the system shall list each Session of the current
    Workspace with its id, command, and state. When the user attaches to one, by `brood attach` or
    in the UI, the system shall send its output since the last attach, up to the bound an ADR sets,
    and let the user drive it as before.
20. **G-20** — When a client watches a Session, the system shall send it the Session's output as it
    comes, without its input reaching the Session and without taking the Session over from the
    client that writes.
21. **G-21** — When the Exec Tunnel of a client attached to a Session breaks, the client shall
    attach to the same Session again within 30 seconds, or detach with a status of its own.
22. **G-22** — When a user runs `brood kill <id>` or ends a Session in the UI, the system shall send
    its process group a signal without attaching to it. It shall send `SIGTERM` unless the user
    names another, and from the UI `SIGHUP` to a login shell, which ignores `SIGTERM`.
23. **G-23** — When a user runs `brood task <label>` or `brood launch <name>`, or picks one in the
    UI, the system shall run the Workspace's VS Code task or launch configuration in it as a process
    Session, without a debugger.
24. **G-24** — When a process in a running Workspace listens on a TCP port, or binds a UDP port
    outside the container's ephemeral range, the system shall serve it on the host's loopback, under
    the attributes `portsAttributes` gives it, unless its `onAutoForward` is `ignore` or the
    Workspace runs on the host's network.
25. **G-25** — When `brood` ends, the forwards of every running Workspace shall stay served by a
    `brood daemon` until the Workspace stops or the daemon is stopped.
26. **G-26** — When a Workspace's Definition names an `appPort` with a host address, the system
    shall serve that port on that address, a Git URL's only where the user allows it.
27. **G-27** — When a local folder's `devcontainer.json`, or the user, names a port of the host's
    loopback, a process in the Workspace shall reach it at the same port of the container's
    loopback, through the Exec Tunnel.
28. **G-28** — When the user, or a local folder's `devcontainer.json`, asks for the host's display
    on a Linux host with Wayland or a local X11 display, a graphical program in the Workspace shall
    show its windows there. Without that ask, the Workspace shall get no display.
29. **G-29** — When a forwarded port's attributes ask to open a browser, or the output of a launch
    configuration matches its `serverReadyAction`, the system shall open the URL in the host's
    browser.
30. **G-30** — When a user starts a new Workspace, the system shall give it the login of Claude
    Code, that of `gh`, both, or none, each from the host or not at all, as the user chooses in the
    settings, or at the start by the CLI or the API, and for `gh` in the start form of the UI. A
    mount of the Definition at their place gives way, and the system shall say so. It shall install
    `gh` and Claude Code where the Workspace has none, unless the user says otherwise, whichever
    logins it gets. It shall start the Workspace also where that fails. Without a choice, a local
    folder gets the default of the settings, and for `gh` that default may follow whether the folder
    has a GitHub remote. A Git URL gets none, unless the user listed its source as trusted and Brood
    made and recorded the clone. Under a rootful engine, a Workspace whose remote user is root gets
    no login of Claude Code, and the system shall say why and how to get it.
31. **G-31** — When a user starts a new Workspace, the system shall give it a git configuration, the
    host's, that of a git profile, or none, as the user chooses in the settings or at the start. The
    Workspace shall read it and never change it. Where it gets the login of `gh`, git shall use that
    login for GitHub.
32. **G-32** — When a Workspace gets the host's login of Claude Code, it shall share that login with
    the host and the other Workspaces, keep its conversations and data in a folder of its own on the
    host, and read the user's settings of Claude Code without changing them. A rebuild shall keep
    that folder. When a user removes a Workspace, the system shall ask whether to keep it.
33. **G-33** — When a user starts Claude Code in a Workspace, the system shall run it interactively
    in a terminal or headless with a prompt, and report the headless result.
34. **G-34** — When a user chats with Claude Code in the UI, the system shall keep one Claude Code
    running for the conversation, pass each prompt to it, show its answers and the tools it uses,
    and pass on each permission it asks for. It shall run on when the page closes.
35. **G-35** — When a user opens the conversations of a Workspace, the system shall list those of
    its folder with their state, let the user go on with one that ended, and offer a copy of any
    other. In the conversation the chat shows, the user can jump to each of their own prompts.
36. **G-36** — When a user opens the UI, it shall show every Workspace and let the user switch
    between them and drive each as the CLI does.
37. **G-37** — When a user runs `brood stats` or opens the UI, the system shall show each running
    Workspace's use of CPU, memory, processes, and I/O, the peaks of one Workspace, and what Brood's
    own processes use.
38. **G-38** — When a user opens the UI, it shall list each container of the engine that Brood did
    not start, stopped ones included, with its state, its ports, its use of CPU and memory, and its
    logs. When the user asks there to start, stop, or remove one and confirms it, the system shall
    do so. It shall remove only a stopped one and keep its volumes. Where the engine itself removes
    one once it stops, the UI shall say before the stop what is lost.
39. **G-39** — When a user opens the UI, it shall list each volume and network of the engine with
    the containers that use it and the size of each volume, and offer no control that changes it.
40. **G-40** — When a user changes a setting, by the CLI or in the UI, it shall hold for the next
    start by either. An option given at the start shall win over it.
41. **G-41** — When `brood serve` names a collector, by its flag, a variable, or the settings, it
    shall send its own and its Workspaces' metrics, logs, and traces to it over OTLP, take up a
    change of the settings within 10 seconds while it runs, show whether each signal arrives, and
    serve on without an error while the collector is out of reach. `OTEL_SDK_DISABLED=true` turns
    the export off, whatever names the collector.
42. **G-42** — When telemetry is on, each new container shall get the variables by which its
    software, Claude Code included, sends to the same collector as `brood serve`, a collector on the
    host's loopback included. Otherwise it shall get none of them.

## Quality Goals

The few properties that drive decisions, in priority order. Every ADR weighs its *Consequences*
against them. Each has a measure concrete enough to settle a disagreement and starts with a bold
`Q-n`, cited like a goal. Security goals, what the system must never do, belong here, derived
from the threats below.

- **Q-1** — Isolation: Brood gives no Workspace a way to the host's container daemon. No container
  Brood starts mounts its socket, and Brood adds no address of it to the environment. A variable the
  Definition itself sets, such as `DOCKER_HOST`, stays as written. No host port Brood forwards into
  a Workspace answers as the daemon's API over plain HTTP when Brood probes it before joining a
  connection. Outside this goal are a daemon that answers only over TLS, and one the host itself
  offers on a network the container reaches. Measured by a test
  (`crates/brood-cli/tests/exec_tunnel.rs`) that inspects a container whose Definition names no
  daemon for a socket among its mounts and a daemon address in its environment, by a test
  (`crates/brood-core/src/workspace.rs`) that finds the socket's mount left out where a Definition
  asks for it, and by a test (`crates/brood-client/tests/forward.rs`) that finds a host port refused
  where a fake daemon answers, at `Listen` and before a connection is joined.
- **Q-2** — Responsiveness: `brood ping` against a running container prints its result in under 2
  seconds, the first upload of the Brood Server included. Measured by a test
  (`crates/brood-cli/tests/exec_tunnel.rs`) in CI on Linux.
- **Q-3** — Robustness of the Exec Tunnel: one tunnel carries 1,000 sequential calls and a 10-minute
  idle period without an error or a reconnect. Measured by a test
  (`crates/brood-cli/tests/exec_tunnel.rs`) of 1,000 calls on one tunnel and by a test
  (`crates/brood-cli/tests/idle_tunnel.rs`) of the idle period, which CI runs weekly and on a change
  of the tunnel's code.
- **Q-4** — Portability: the same `brood` works with Docker, rootful and rootless Podman, and
  Kiri on Linux hosts on x86_64, against Linux containers on x86_64. Measured by the CI matrix.
  The Brood Server is also built for aarch64 containers, which no test measures.
- **Q-5** — Simplicity of the container side: the Brood Server is one static binary with no
  runtime dependency in the container. It listens on one Unix socket, in a directory that only
  its user enters, and on a port of the container's loopback only while a client's `Listen` names
  it. Measured by a test (`crates/brood-cli/tests/exec_tunnel.rs`) that runs it in a
  `scratch`-based image and, without `Listen`, finds no TCP listener and no Unix listener but
  that socket.
- **Q-6** — Robustness against a host folder that does not answer: a start, a rebuild, a clone
  into a host folder, the start preview, and the listing of the host's folders give up a folder
  that does not answer within 10 seconds, and `brood serve` runs at most 16 reads of folders at
  once. Measured by the tests of `crates/brood-core/src/bounded.rs` and of
  `crates/brood-api/tests/api.rs` that hold the read of a folder.

## Non-Goals

What this project explicitly does not try to do.

- An editor or a debugger of its own: Brood opens terminals, files, and agents, runs tasks and
  launch configurations without a debugger, and leaves editing and debugging to the tools a team
  already uses.
- An agent of its own: Brood runs Claude Code as its own program and shows what it says. It calls no
  model itself.
- Kubernetes and a remote host, for now: the backend is kept open for them, and nothing is built for
  them yet.
- Several users of one `brood serve`, and access to it from another machine: it answers on the
  host's loopback to the one user who holds its token.
- A complete implementation of the Dev Container specification: Brood interprets the subset its
  Workspaces need, accepts by name what an ADR lists as not acted on, and refuses everything else by
  name (G-9).
- A container runtime or orchestrator: Brood drives the engine a host already runs. It starts,
  stops, or removes a container it did not start only one at a time, when the user confirms it
  (G-38), and changes no volume or network of the engine (G-39).
- Taking over a container Brood did not start as a Workspace, such as a Dev Container of VS Code.

## Constraints

What the solution has to live with regardless of the better choice: platforms, standards,
systems to interoperate with, limits of time, budget, and team. A constraint not written here is
rediscovered as a rejected alternative in an ADR.

- Language: Rust, with one pinned toolchain and one lockfile for the whole workspace.
- Hosts: Linux on x86_64. Containers: Linux on x86_64 and aarch64.
- Container engines: those with a Docker-compatible API. Docker, Podman, and Kiri are the ones Brood
  is tested with (Q-4).
- No Node.js and no other implementation of the Dev Container specification on the host: Brood
  reads `devcontainer.json` itself.
- NUC's Dev Container rules bind the Workspaces Brood starts: no host daemon in the container
  ([NUC-container-hides-host-daemon §2](adr/NUC-container-hides-host-daemon.md)), Features pinned by
  a lockfile ([NUC-container-hides-host-daemon §3](adr/NUC-container-hides-host-daemon.md)), and one
  path per project ([NUC-container-hides-host-daemon §5](adr/NUC-container-hides-host-daemon.md)).
- Web UI: its controls come from hivevm's design system facet, which Brood shares with other
  hivevm projects ([ARC-web-ui-controls-from-facet](adr/ARC-web-ui-controls-from-facet.md)).
- Team: one maintainer with coding agents. GitHub hosts the code and CI.

## Threats & Forbidden Actions

The assets, the actors who threaten them, and the trust boundaries between the parts. Then what
the system must never do, regardless of what a task asks. A prohibition not written here does not
exist for an agent. One a test can decide is restated as a `Q-n`, so that it is verified.

- **Assets:**
  - the host's container daemon, which is root-equivalent on the host;
  - the credentials of the agents and of git, such as `~/.claude` and the `gh` token;
  - the source code, the branches, and the conversations of the agents of each Workspace;
  - the files and the environment of the host beyond what a Workspace is given.
- **Actors and trust boundaries:**
  - The boundary runs between the host and each Workspace. `brood` on the host holds the
    Docker API. The Brood Server in the Workspace holds nothing of the host but what the
    Workspace mounts and the ports of the host's loopback named for it.
  - A coding agent in a Workspace, or a repository cloned from a Git URL with its
    `devcontainer.json`, is not trusted with anything beyond its own Workspace.
  - One Workspace is not trusted with another's files or credentials beyond what the user
    configured to share.
  - The Definition of a local folder is trusted as the user's own. Whoever writes to that folder, an
    agent in its Workspace included, decides what the next start does on the host.
  - Every process in a Workspace can read a login the Workspace is given.
  - A web page in the user's browser, or another user of the host, is not trusted with the API of
    `brood serve`.
- The system shall never mount the host's container daemon socket into a Workspace (Q-1).
- The system shall never open a network port for the Brood Server beyond the container's loopback
  ports a client's `Listen` names; it speaks to the host only through the Exec Tunnel (Q-5).
- The system shall never place a Brood Server binary in a Workspace that does not match the
  version of the client that placed it.
- The system shall never run a command on the host, open a port of the host, or give the host's
  display, a login, a folder of the host, or the value of a variable of the host to a Workspace
  because the `devcontainer.json` of a Git URL asks for it, without the user's instruction.
- The system shall never read a file outside the clone of a Git URL because its Definition or a
  symbolic link points there.
- The system shall never copy, print, log, or send the content of a login's file.
- The system shall never answer a request to the API of `brood serve` without its token, nor listen
  for one beyond the host's loopback.
- The system shall never push a branch or act on GitHub for a Workspace without the user's
  instruction.
- The system shall never start, stop, or remove a container it did not start without the user's
  confirmation, nor change a volume or network of the engine (G-38, G-39).

## Assumptions

What is believed true today and would invalidate the decisions above if it turned out false:
expected scale, the shape of the data, who operates the result, which dependency stays
maintained.

- Teams beyond the maintainer's own pay the cost of the problem above; no evidence exists yet.
- A team runs up to about ten Workspaces at once on one host.
- Every Workspace is a Linux container whose architecture is x86_64 or aarch64, and `docker exec`
  into it works for its remote user.
- The Dev Container JSON reference stays stable enough that the subset Brood interprets, Features
  included, serves the definitions teams use, and grows one property at a time.
- The Docker-compatible APIs of Podman and Kiri cover the calls Brood needs, as Q-4 measures:
  building an image and committing a container to one, creating and starting a container, upload
  into it, exec with attached standard streams, reading a container's use and logs, and listing
  containers, volumes, and networks.
- gRPC over the standard streams of `docker exec` carries a long-lived session reliably, as Q-3
  measures.
- Claude Code keeps what the chat relies on, though its documentation does not cover all of it: the
  control requests of a headless run, among them the one for Remote Control, and the form of its
  transcripts.
- Claude Code's release folder keeps naming the version of each channel and the SHA-256 of each
  binary.
