# SEC-host-access-asked-for-urls: A Git URL's Definition mounts a host path and reads a host variable only where the user allows each by name

- **Status:** ⚪ superseded by SEC-host-access-asked-each-start
- **Date:** 2026-12-20
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, every command that creates a Workspace from a Git URL

## Context

A repository cloned from a Git URL is not trusted with anything beyond its own Workspace (*Threats &
Forbidden Actions*). Its Definition may still bind any host folder that holds no login, such as
`~/.ssh`, and read any variable of the host that is not known to hold one. The specification names
this as a known gap. On 2026-12-20 the maintainer decided to close it.

Forces:

- **Other reaches are closed already.** A Git URL gets a command on the host, a port, the display,
  and a login only by an option of the user.
- **Some Definitions need a path.** A package cache of the host, for example, is bound on purpose.
- **A variable often stands in a path alone.** NUC projects write `${localEnv:HOME}/.claude` as the
  source of a bind. Who sees the path there need not be asked for `HOME` again.
- **A permission ages.** An agent in the Workspace can change the Definition of its clone. The next
  new container starts by the changed one.

The maintainer chose that Brood refuses the start and names what is asked for, that the user allows
exactly that, and that nothing is remembered.

## Decision

We will refuse a Git URL's Definition each path and variable of the host that the user did not allow
by name at that start.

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
   source, nor on the container. A start of an existing container asks for none, since its mounts
   stay.
8. **Other rules win.** A permission lifts no other refusal, such as those for the engine's socket,
   another clone, or a login.

**Out of scope:**

- a local folder's Definition;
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
- Positive: the known gap of the threats closes.
- Negative / trade-offs: a Git URL that started until now may be refused. The message holds the
  options to add.
- Negative / trade-offs: a rebuild asks again, also for one's own repository.
- Negative / trade-offs: the user can allow a path without knowing what it holds.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- Unit tests of `brood-core` refuse a bind, a volume named by an absolute path, and a variable in
  each property that takes one. They check that the message names all of them at once, and no value.
- They start with exactly what was allowed. They refuse a path below or above an allowed one, and
  one that a symbolic link leads elsewhere.
- They check that a trusted source and a permission of an earlier start allow nothing.
- A test of the API checks the lists of the refusal, and one of the page checks that no entry is
  checked.
