# SEC-host-paths-as-kernel-resolves: A Definition reaches the host user's home only through the Workspace folder and the logins, and each host path reads as the kernel resolves it

- **Status:** 🟡 proposed
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, `brood up`, `brood rebuild`, the start and the rebuild of a Workspace through the API, the start preview of the API, the clone of a Git URL into a host folder, and the host's `curl` that loads the copies of Claude Code and `gh`
- **Supersedes:** [SEC-home-reached-by-named-folders](SEC-home-reached-by-named-folders.md)

## Context

[SEC-home-reached-by-named-folders](SEC-home-reached-by-named-folders.md) refuses each mount of a
Definition into the home but named folders. Its clause 2 compares paths "with `..` removed and
every symbolic link resolved". It names no order of the two.

The code read the clause in two ways:

- `claude::resolved` drops each `..` by its text first, then resolves the links of what exists.
- `git::host_parent` follows each link where it stands, so a `..` after a link leaves its target.
- Commit 1f7a9799 kept the two rules apart, and no ADR said why.

A source `<folder>/l/..`, with `l` a link into the home, names the Workspace folder by its text. The
kernel names the folder that holds the link's target, in the home. The plan one-place-per-concept
asked each engine of CI what it binds:

- Kiri 0.3.0 bound the home's folder, as the kernel resolves the source.
- Docker and Podman bound the Workspace folder, as the text names it.

So the home's rule let the home pass on Kiri. On 2026-12-26 the maintainer decided the fix: the
home's rule judges each source by its text and as the kernel resolves it. It refuses where either
refuses. A login's folder stays left out only where both readings name it. Commit f19a2a04 holds
this in `crates/brood-core/src/home.rs`, beside `resolved`.

Other checks still read a host path by one reading of their own:

- the engine's socket, by `resolved`;
- the paths a Git URL's Workspace asks for, by `resolved`;
- the place of other repositories' clones, by `resolved`;
- Brood's own folders, the home, the data folder of Claude Code, and the host's `curl`, by
  `resolved`;
- the folder of a clone into a host folder, and the start preview, by `host_parent`.

Each such copy has cost fixes in more than one place. The commits 97074bff and 431d64a4 are two of
them. A backlog entry named a new clone folder after a link and dots, and a fix closed it.

[API-host-folder-reads-bounded](API-host-folder-reads-bounded.md) bounds a start's reads of its
folder by one budget. Its *Out of scope* leaves out the reads of a start's checks. These checks
resolve each source outside the budget, so a folder that hangs holds the start.

On 2026-12-26 the maintainer also decided these points:

- This ADR states SEC-home-reached-by-named-folders whole, and widens its clause 2 to every host
  path.
- A source that an engine binds is judged by both readings.
- A path that Brood opens itself is read as the kernel resolves it alone.
- The checks of a start read within the budget of API-host-folder-reads-bounded.
- A relative or empty `HOME` or XDG variable counts as unset for every folder found from it.

Every clause keeps its number. Clause 2 changes and gains the one module. Clause 7 names its file's
reading. *Out of scope* drops the reads of a start's checks and names a mount's target. Nothing else
of the decision changes.

The forces of the old ADR carry over:

- **One Workspace is not trusted with another's files.** The specification's threats say so. G-34
  and G-8 install from the copies into every Workspace.
- **The Definition of a local folder is the user's own.** An agent in the Workspace may write it. So
  a mount of the home there is no proof that the user chose it.
- **What a Workspace needs of the home is short.** It needs its own folder, the logins Brood gives,
  and git's configuration. Brood brings git's configuration in a volume of its own.
- **git's configuration folder may hold secrets.** git's `store` helper keeps passwords in
  `~/.config/git/credentials`, in plain text.
- **A container keeps its mounts.** A start of a container that exists changes none of them
  ([SEC-logins-host-or-none §5](SEC-logins-host-or-none.md)).
- **Refusals stand before the engine**
  ([SEC-host-access-asked-each-start §5](SEC-host-access-asked-each-start.md)).
- **G-11 asks Brood to name what it does not act on.** A refusal names the mount and what to do.

Three forces are new:

- **An engine may bind either reading.** Ticket 01's engine test found both among the engines of
  CI. A new engine or version may change sides.
- **Brood itself goes where the kernel goes.** A clone, a read, and a run of `curl` all follow the
  kernel.
- **One copy of a rule is fixed once.** A review cannot see the copy it is not shown.

## Decision

We will refuse each mount from the host in the home or holding it, but named folders, and read
each host path by one rule.

1. **Refused.** Brood must refuse such a mount before any call to the engine.
   - It holds for the Definition's `mounts` and its `workspaceMount`.
   - It holds for every choice of logins, for a local folder and a Git URL alike.
   - It holds for each new container, of `brood up`, `brood rebuild`, and the API.
   - It holds for a Definition's mount of git's configuration, `~/.gitconfig` and `~/.config/git`,
     read-only or not.
   - A mount from the host is a bind, or a volume whose source is an absolute path.
   - So `~`, `/home`, `/var/home`, `/`, `~/bin`, `~/.local`, `~/.ssh`, and `~/.m2` are each refused.
2. **The home and a host path.** The home is the folder that `HOME` names.
   - Brood must read a host path by two readings, and by no other.
   - The kernel's reading follows each symbolic link where it stands. A `..` after a link leaves
     the link's target.
   - In the kernel's reading, a part that does not exist counts as a folder that may be made. A
     `..` after it leaves it.
   - The text's reading removes each `..` with the name before it. It then resolves the links of
     what exists.
   - Brood must judge a source that an engine binds by both readings, since an engine may bind
     either.
   - Brood must refuse such a source where either reading is refused.
   - A mount that the logins leave out passes as a login's only where both readings name it.
   - A mount passes as Brood's own only where both readings name it.
   - Brood must leave a mount out as the engine's socket where either reading names the socket.
   - Brood must read a path that it opens or names itself by the kernel's reading alone.
   - These paths are the Workspace folder, a clone target, the folders of the start preview, and
     the host's `curl`.
   - So are the home, Brood's own folders, the login folders, and the data folder of Claude Code.
   - Where Brood gives the engine the path it compared in place of the source, the kernel's
     reading alone judges it.
   - So a link `x` to `~/.gitconfig` in the Workspace folder, mounted as
     `${localWorkspaceFolder}/x`, is refused.
   - So is `${localWorkspaceFolder}/l/..`, where `l` is a link to a folder in the home.
   - Brood must refuse a mount from the host whose source is no absolute path.
   - Brood must find a folder of the host from `HOME` or an XDG variable only where it names an
     absolute path.
   - A relative or empty variable counts as unset.
   - Where `HOME` is unset, empty, or no absolute path, Brood must refuse each mount from the host.
   - A command that needs a folder found from such a variable must refuse, and name the variable.
   - `brood serve` keeps no file of its port then, and says so.
   - One module of `brood-core`, `crates/brood-core/src/paths.rs`, must hold both readings.
   - No other module of `brood-core` may resolve a host path.
   - Brood must read each host path of a start's checks within the start's budget.
   - That is the budget of a start, a rebuild, or a clone into a host folder, by
     API-host-folder-reads-bounded §2.
   - A read given up fails the start as API-host-folder-reads-bounded §4 says.
3. **The Workspace folder.** The mount of the Workspace folder passes, and so does each mount whose
   source lies in it.
   - The Workspace folder is the local folder started, or the clone in a host folder.
   - Brood must refuse a Workspace folder that is the home or holds it, such as `brood up ~`.
   - Brood must refuse a Workspace folder that lies in or holds one of Brood's own folders.
   - These are the folders `brood` of the host user's configuration, cache, data, and state.
   - So is the folder that `claude.dataFolder` names, wherever it lies.
   - Brood must refuse a Workspace folder that is, holds, or lies in the host's folder of Claude
     Code or of `gh`, such as `brood up ~/.claude`.
4. **Brood's own mounts.** Only these mounts that Brood adds itself pass, as writable as their ADR
   decides. Any other mount of the home fails, Brood's own of an older version included.
   - The host's file `hosts.yml` of `gh` alone, writable, by
     [SEC-logins-host-or-none](SEC-logins-host-or-none.md). It keeps its owner.
   - The folder around it in the container belongs to the Workspace's remote user, by
     [SEC-logins-host-or-none §3](SEC-logins-host-or-none.md).
   - Never `gh`'s whole folder, nor its `config.yml`.
   - Never Claude Code's whole folder as one writable mount without the entries read-only over it.
   - The host's Claude Code folder as the base, writable, by
     [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md).
   - Each entry at the top of that base, read-only over it, but the shared state files, by the
     same ADR.
   - The seed of the host's plugins, read-only at `/brood/claude-plugins`, by the same ADR.
   - The Workspace's own folders under `claude.dataFolder`, by the same ADR.
   - Where the login of Claude Code is withheld, the subfolder `config` of the Workspace's data
     folder alone, by the same ADR.
   - A read-only bind of the copy of git's configuration under `brood/git`, on a container from
     before the volume ([SEC-git-config-in-a-volume §17](SEC-git-config-in-a-volume.md)).
   - The display's cookie under the state folder `brood`, by
     [SEC-host-display-for-workspace](SEC-host-display-for-workspace.md).
   - Brood must refuse a Definition's mount of any of these sources, of one in them, and of one
     that holds them.
   - Brood must judge each bind of a new container by clauses 1 to 4 before the engine creates
     it, Brood's own mounts included.
   - Brood must refuse a Definition's mount of the folder that `claude.dataFolder` names, of a
     folder in it, and of one that holds it, wherever it lies.
   - Brood must refuse a Definition's mount of a folder `brood` of the host user's, wherever it
     lies. So must it a folder in one, and one that holds one.
   - These are the folders `brood` of the configuration, the cache, the data, and the state.
   - Brood must refuse a Definition's mount of the host's folder of Claude Code or of `gh`,
     wherever it lies. So must it a folder in one, and one that holds one.
   - These are the folders of
     [SEC-logins-host-or-none §1](SEC-logins-host-or-none.md): the one a variable names, and each
     default beside it.
   - A mount of the Definition that a logins ADR leaves out and names is not refused here.
5. **A container that exists.** Brood must refuse to start a container that has a mount from the
   host which clauses 1 to 4 do not let pass.
   - So is one created with `gh`'s whole folder, or Claude Code's whole folder, as an older Brood
     mounted them.
   - It holds for every start, of `brood up` and the API, whatever its source.
   - Brood must refuse before it starts the container or runs anything in it.
   - The message must name each such mount, and say that a rebuild applies this rule.
   - This holds in place of the mounts that a container keeps
     ([SEC-logins-host-or-none §5](SEC-logins-host-or-none.md)), for these mounts alone.
   - No such container starts until it is rebuilt.
6. **Nothing lifts it.** No choice of logins, trusted source, or `--allow-host-path` lifts this
   refusal. The refusals of other ADRs stand beside it.
7. **The host's `curl`.** Brood must take the `curl` that loads the copies only from a folder of
   `PATH` outside the home.
   - The file and the home compare by the kernel's reading of clause 2.
   - Where `HOME` is unset or empty, Brood takes no `curl`.
   - The rule of clause 2 for a `HOME` that is no absolute path holds for the mounts alone. Here, a
     relative `HOME` does not count as unset.
   - Where none is left, the host has no `curl`, and the fallbacks of the copies hold:
     - the cached copy, by
       [OPS-programs-installed-from-host-copies §8](OPS-programs-installed-from-host-copies.md);
     - else Anthropic's installer for Claude Code, by
       [OPS-programs-installed-from-host-copies §9](OPS-programs-installed-from-host-copies.md);
     - else `gh` named missing, by
       [OPS-programs-installed-from-host-copies §10](OPS-programs-installed-from-host-copies.md).
8. **Named.** The refusal must name the Definition, the mount's source and target, and the reason.
   - The reasons are: in the home, holds the home, meets Brood's own folder or a login's, no
     absolute path, or no `HOME`.
   - It must say what to do: drop the mount, or move its folder out of the home.
   - For a container that exists, it must say to rebuild it, as clause 5 says.
   - The API must answer the start or the rebuild with this refusal and its message.
   - The API's refusal carries no field `logins`, since no choice of logins lifts it.

**Out of scope:**

- what a Workspace writes into the host user's files that it is given, such as its own folder;
- folders outside the home, such as `/etc` or `/srv`, and other users' homes;
- what `initializeCommand` reads or writes on the host;
- a symbolic link that a process puts in the place of a path after the container was created;
- a symbolic link swapped in between Brood's check and the engine's create of the container;
- a Feature's mounts, whose mounts of a host path are refused already
  ([API-definition-subset-grown-by-adrs §11](API-definition-subset-grown-by-adrs.md));
- a mount's target, a path in the container, which compares by its text;
- the read of a build context, and the listing of the host's folders.

## Latitude

None.

## Alternatives considered

- **The text's reading alone** — what `claude::resolved` did for the home's rule until ticket 01.
  Kiri binds what the kernel resolves, so `<folder>/l/..` reached the home on Kiri.
- **The kernel's reading alone, also for a bound source** — Docker and Podman bind the text's
  reading. A source whose text names the home and whose kernel reading names the Workspace folder
  would pass.
- **Rewrite each bound source to the kernel's reading** — the engine would then bind one path, and
  one reading would do. It changes what a Definition binds on Docker and Podman. A user who reads
  the engine's inspect output finds another source than the Definition's.
- **The two readings in each module that judges a path** — what the code has. Each new check picks
  its own, and a fix of one misses the others.
- **Revise ARC-workspace-paths-and-clone-targets in place of this ADR** — that ADR decides where a
  Workspace lies, not what of the host it reaches. The maintainer named the home's ADR.
- **Leave the checks of a start outside the budget** — a folder that hangs holds the start, and the
  bound of a start's folder promises less than it says.
- **Leave it as it is** — the home's rule holds on every engine since ticket 01. The other checks
  keep their own readings, and the next copy drifts unseen.

## Sources / Prior art

- [SEC-home-reached-by-named-folders](SEC-home-reached-by-named-folders.md), whose decision this
  record states whole, and its sources.
- [API-host-folder-reads-bounded](API-host-folder-reads-bounded.md), its clauses 2 and 4 and its
  *Out of scope*.
- [SEC-host-access-asked-each-start §4](SEC-host-access-asked-each-start.md), which mounts the
  resolved path it compared.
- [SEC-engine-socket-kept-out §1](SEC-engine-socket-kept-out.md), which compares the socket with
  its links resolved.
- The engine test `a_mount_of_dots_after_a_link_into_the_home_never_binds_the_home` of
  `crates/brood-cli/tests/workspaces.rs`, commit 64f2acad, and its runs in CI on Docker, Podman,
  and Kiri.
- The commits f19a2a04 and 80d8a282, the home's rule by both readings, and 1f7a9799, 97074bff, and
  431d64a4.
- The code read on 2026-12-26: `resolved` and `unfollowed` in `crates/brood-core/src/claude.rs`,
  `as_the_kernel` in `crates/brood-core/src/home.rs`, and `host_parent` in
  `crates/brood-core/src/git.rs`.
- POSIX.1-2017, *Pathname Resolution*: each link is followed where it stands, and `..` names the
  parent of what resolved so far. Recalled, not read again for this record.
- The Linux `path_resolution(7)` manual page, which says the same of the kernel. Recalled, not read
  again for this record.

## Consequences

- Positive: the home's rule holds on every engine, whichever reading it binds.
- Positive: every check of a start reads a host path by the same two readings. A fix of the rule is
  made once.
- Positive: the folder a clone goes to, the start preview, and Brood's own folders name the path
  the kernel opens.
- Positive: a folder that hangs gives a start's checks up within the start's budget (G-3, G-4).
- Positive: a relative `HOME` names no folder anywhere. Nothing works out a relative folder from
  it.
- Negative / trade-offs: a source whose two readings differ is refused more often. A Definition
  that binds `<folder>/l/..` with `l` out of the home may stop starting.
- Negative / trade-offs: the checks of the engine's socket, the clones' place, and the paths a Git
  URL asks for may refuse or ask where they did not.
- Negative / trade-offs: under a relative `HOME`, `--display` is refused, and `brood serve` keeps no
  file of its port.
- Negative / trade-offs: each read of the kernel's reading reads the host once per part. A start
  with many mounts reads more, within its budget.
- Negative / trade-offs: the consequences of SEC-home-reached-by-named-folders carry over. Brood's
  own writable mounts of clause 4 still reach other Workspaces.
- Follow-ups: a way to give a Workspace a folder of the home on purpose, such as a named permission
  for one start, if users ask for one.

## Enforcement

Its new tests cite it by `Verifies:` already. The tests of the ADR it supersedes move their markers
to it at its acceptance. The tests of SEC-home-reached-by-named-folders carry over.

- A table of cases at the seam of `crates/brood-core/src/paths.rs` decides both readings.
  - It holds `<folder>/l/..` with `l` a link, a missing part with a `..` after it, and a relative
    path.
- One table of cases judges `<folder>/l/..` by the home's rule, as a clone target, and as the start
  preview's folder.
  - The home's rule refuses it. The clone target and the preview name the folder the kernel
    resolves.
- The unit tests of `crates/brood-core/src/home.rs` refuse a source by either reading.
  - They refuse `<folder>/l/..` with `l` into the home, and `~/x/l/..` with `l` out of the home.
  - They let a login's folder pass only where both readings name it.
- A unit test per check of a start decides its reading. The engine's socket and the clones' place
  refuse by either reading. A Git URL asks for the path the kernel resolves.
- A unit test per rule refuses a login's mount. The socket's and the clones' rules refuse it where
  a start is checked, the home's rule before the create.
- A test of a start per source, a rebuild included, gives a login's mount that only the last check
  refuses, and finds no container created.
- A table of cases at the seam of `crates/brood-core/src/xdg.rs` gives none for a relative or
  empty variable.
- A unit test of the display under a relative `HOME` finds the refusal that names `HOME`.
- A test of `brood serve` under a relative `HOME` finds no file of its port.
- A unit test of a start holds a folder that a check reads, and finds the start given up within
  the bound.
- The engine test `a_mount_of_dots_after_a_link_into_the_home_never_binds_the_home` finds no
  engine of CI binding the home.
- A structural test finds `std::fs::canonicalize` in no source of `brood-core` but `paths.rs` and
  the read of a build context.

**Not mechanically decidable:** that a path a new check compares goes through `paths.rs` by the
right reading. The structural test sees a call of `canonicalize`, not a comparison by its text. The
review of a change that compares a host path checks it.
