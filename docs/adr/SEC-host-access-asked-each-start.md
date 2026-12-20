# SEC-host-access-asked-each-start: Each start of a Git URL's Workspace reaches the host only where the user allows it, also one by the folder of its clone

- **Status:** 🟢 accepted
- **Date:** 2026-12-20
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, every command that creates a Workspace from a Git URL or starts it again
- **Supersedes:** [SEC-host-access-asked-for-urls](SEC-host-access-asked-for-urls.md)

## Context

A repository cloned from a Git URL is not trusted with anything beyond its own Workspace (*Threats &
Forbidden Actions*). The superseded ADR let its Definition mount a path of the host and read a
variable of the host only where the user allows each by name. Two things stayed open:

- **A container that exists.** The superseded ADR said that its start asks for no permission. But
  such a start fills variables of the host into what it runs, from the Definition as it is now. The
  code asks for these, against the ADR's words.
- **A clone in a host folder.** The container of a clone made by `--into` has that folder as its
  source, so *Start* in the web UI names the folder. Brood then takes it for a local folder. An
  agent in the Workspace can write an `initializeCommand` into the Definition. A test showed that
  the next *Start* runs it on the host unasked, and fills in any variable. The specification forbids
  both.

Forces:

- **Other reaches are closed already.** A Git URL gets a command on the host, a port, the display,
  and a login only by an option of the user.
- **Some Definitions need a path.** A package cache of the host, for example, is bound on purpose.
- **A variable often stands in a path alone.** NUC projects write `${localEnv:HOME}/.claude` as the
  source of a bind. Who sees the path there need not be asked for `HOME` again.
- **A permission ages.** An agent in the Workspace can change the Definition of its clone. The next
  new container starts by the changed one.
- **The container knows its origin.** Since 0.7.0 Brood writes the label `brood.from-url` on each
  container. An agent in the Workspace cannot change it, as it can the clone's `.git/config`.

The maintainer chose that Brood refuses the start and names what is asked for, that the user allows
exactly that, and that nothing is remembered.

## Decision

We will refuse a Git URL's Definition what the user did not allow it of the host at that start. A
start by the folder of its clone is no exception.

1. **Sources.** This holds for each new container of a source from a Git URL, cloned into the volume
   or into a host folder. A local folder is the user's own.
2. **Paths.** A path is the source of each mount from the host that the Definition names. Such a
   mount is a bind, or a volume whose source is an absolute path.
   - The clone's own mount and each mount that Brood adds need no permission. Neither does one of
     what lies in the clone once symbolic links are resolved.
   - A mount that Brood leaves out needs none either, such as one of a login folder or of the
     engine's socket.
3. **Variables.** A variable is each `${localEnv:<name>}` of the Definition, with or without a
   default, and whether or not the host sets it. One that stands only in the source of a bind needs
   no permission of its own, since the path shows it.
4. **Allowed by name.** `brood up --allow-host-path <path>` and `--allow-host-env <name>` each allow
   one, and may be given several times. The API's start takes `allowHostPaths` and `allowHostEnv` as
   lists.
   - Brood must compare paths with `..` removed and symbolic links resolved. A permission covers
     that path alone, and no path below or above it.
   - Brood must mount the resolved path that it compared.
   - Brood must not print the value of a variable.
5. **Refusal.** Brood must refuse before it pulls, builds, or runs anything of the Definition. The
   message must name every path, with whether it is writable, and every variable that lacks a
   permission, together with the options that allow them. The API must answer the same as lists.
6. **In the web UI.** A refused start must show these lists, each entry with a checkbox that is not
   checked. The user starts again with the entries they check.
7. **Not kept.** Brood must not store a permission, neither in the settings, nor by a trusted
   source, nor on the container.
8. **Other rules win.** A permission lifts no other refusal, such as those for the engine's socket,
   another clone, or a login.
9. **A container that exists.** Its start asks for no path, since its mounts stay. It must ask for
   each variable that it fills in from the Definition as it is now:
   - at each start, those of `workspaceFolder`, `remoteUser`, and `containerUser`;
   - where it runs the start command, those of `postStartCommand`;
   - where it runs the create commands again, those of `onCreateCommand` and `postCreateCommand`.
10. **Its origin.** Brood must treat the start of a container that exists as a Git URL's, also where
    the start names a folder. This holds where one of these is true:
    - its label `brood.from-url` says so;
    - it has no such label, and its source is a clone that Brood recorded.
11. **What follows from the origin.** Such a start must refuse the `initializeCommand` as
    [SEC-lifecycle-and-host-commands §4](SEC-lifecycle-and-host-commands.md) says for a Git URL. It
    must also ask for the host's ports and display as a Git URL's start does. A refusal must name
    the options, and that `brood rm` and `brood up <folder>` make the folder a local one.

**Out of scope:**

- a local folder's Definition, and with it a clone whose container the user removed and whose folder
  they then start;
- the logins of a container that exists, which it keeps;
- what an `initializeCommand` reads on the host, which its own option allows;
- a symbolic link that a process puts in the place of a path after the container was created;
- permissions for a folder with all below it.

## Latitude

None.

## Alternatives considered

- **Leave it, as a known gap** — VS Code does not ask either. A repository nobody read then gets the
  user's SSH keys by one line.
- **Never allow it** — nothing to confirm. A repository that needs a cache would start only as a
  local folder, and its `initializeCommand` would run unasked then.
- **One option that allows all** — short to type. The user would allow what they did not read, and a
  path added later would pass with it.
- **Remember it for a trusted source** — fewer questions for one's own repositories. Nobody would
  read a later change of the Definition.
- **Leave out the mount and start all the same** — as Brood does for a login. The Workspace would
  miss a folder its Definition needs, and fail later by a message that does not say why.
- **Ask an existing container for nothing**, as the superseded ADR had it — an agent that changes
  the start command would read every variable of the host at the next start.
- **Take a clone in a host folder for a local one at each start**, as before — no question for a
  folder the user chose. The user chose the place, and not what an agent writes into the Definition.
- **Tell the origin from the clone's `.git/config`** — it works without a container. An agent in the
  Workspace can change the file.
- **Only *Start* in the web UI asks** — fewer questions at the command line. `brood up <folder>`
  reaches the same container, and the same changed Definition.
- **Ask each container without the label where its folder has a git remote**, as a rebuild does —
  safer for containers from before 0.7.0. Every older local folder of a repository would be asked at
  each start, and not once as by a rebuild.
- **Ask for a variable only where the host sets it** — fewer questions. The answer would tell a
  repository's author nothing, but the same start would pass on one host and fail on another.

## Sources / Prior art

- Visual Studio Code, *Workspace Trust*: one question for a folder, and all of its Definition after
  it, as [SEC-logins-given-by-trusted-sources](SEC-logins-given-by-trusted-sources.md) cites it —
  <https://code.visualstudio.com/docs/editing/workspaces/workspace-trust>.
- The options of Deno that allow one path or one variable by name, as known; the page was not opened
  for this record — <https://docs.deno.com/runtime/fundamentals/security/>.

## Consequences

- Positive: no Git URL reads a file or a variable of the host that the user did not name.
- Positive: an agent in the Workspace of a Git URL gets no command on the host by changing the
  Definition of its clone.
- Negative / trade-offs: a clone in a host folder that started by its folder until now may be
  refused. The message holds the options to add.
- Negative / trade-offs: the web UI offers no host ports at a start. Such a Workspace of a clone in
  a host folder needs `brood up --allow-host-ports`, as one in the volume does already.
- Negative / trade-offs: a container from before 0.7.0 whose clone Brood did not record still counts
  as a local folder's, until it is rebuilt.
- Negative / trade-offs: a rebuild asks again, also for one's own repository.
- Negative / trade-offs: the user can allow a path without knowing what it holds.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- Unit tests of `brood-core` refuse a bind, a volume named by an absolute path, and a variable in
  each property that takes one. They check that the message names all of them at once, and no value.
- They start with exactly what was allowed. They refuse a path below or above an allowed one, and
  one that a symbolic link leads elsewhere.
- They check that a trusted source and a permission of an earlier start allow nothing.
- They refuse each variable of clause 9 at a start of a container that exists, and none that it
  keeps from its creation.
- They start the container of a clone by its folder, with the label, without it, and with a record
  alone. They check that the `initializeCommand` does not run, and that no variable is filled in.
- They check that the same folder without a container starts as a local one.
- A test of the API checks the lists of the refusal, and one of the page checks that no entry is
  checked.
