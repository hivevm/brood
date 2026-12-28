# SEC-home-via-workspace-and-logins: A Definition reaches the host user's home only through the Workspace folder and the logins, and each host path reads as the kernel resolves it

- **Status:** 🟢 accepted
- **Date:** 2026-12-28
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, `brood up`, `brood rebuild`, the start and the rebuild of a Workspace through the API, the start preview of the API, the clone of a Git URL into a host folder, and the host's `curl` that loads the copies of Claude Code and `gh`

## Context

A Workspace's Definition can mount any path of the host. The host user's home holds what reaches
other Workspaces:

- the cache of verified copies of Claude Code and `gh`, which
  [OPS-programs-current-from-host-copies §6](OPS-programs-current-from-host-copies.md) keeps from
  a Workspace, and from which every other Workspace is installed;
- the host's `curl` on `PATH`, which may lie in a folder of the home such as `~/bin` or
  `~/.local/bin`, and which loads those copies;
- the folder `brood` of the host user's configuration, with the settings, the trusted sources, and
  `clones.json`;
- the state folder `brood`, with the display cookies of other Workspaces
  ([SEC-host-display-only-where-asked](SEC-host-display-only-where-asked.md));
- the login folders, which each Workspace under that login reads.

A Workspace that writes one of them chooses what another installs or runs, `gh` as root included.
On 2026-12-22 the maintainer decided to refuse every way into the home but named ones, for every
choice of logins, and to refuse the start of a container that has another until it is rebuilt. On
2026-12-23 the maintainer added that a `HOME` that names no absolute path counts as unset, and that
the home's rule alone keeps a Definition from a login's folder out of the home. Release 0.9.1
removed the checks of the logins that the home's rule made redundant, and refused a Feature's mount
of a host path.

A rule that compares paths must also say how it reads one. A path such as `<folder>/l/..`, with `l`
a link into the home, names the Workspace folder by its text. The kernel names the folder that
holds the link's target, in the home. The engine test
`a_mount_of_dots_after_a_link_into_the_home_never_binds_the_home` of
`crates/brood-cli/tests/workspaces.rs` asked each engine of CI what it binds:

- Kiri 0.3.0 bound the home's folder, as the kernel resolves the source.
- Docker and Podman bound the Workspace folder, as the text names it.

The home's rule had read each source by its text, so it let the home pass on Kiri. Other checks
each read a host path by a reading of their own: the engine's socket, the paths a Git URL's
Workspace asks for, the place of other repositories' clones, Brood's own folders, the host's
`curl`, the folder of a clone into a host folder, and the start preview. Each such copy cost fixes
in more than one place; the commits 97074bff and 431d64a4 are two of them. A backlog entry named a
new clone folder after a link and dots, and a fix closed it.

On 2026-12-26 the maintainer decided these points, and commit a6001800 began them:

- The home's rule judges each source by its text and as the kernel resolves it, and refuses where
  either refuses. A login's folder stays left out only where both readings name it.
- Every host path is read by the same rule. A source that an engine binds is judged by both
  readings. A path that Brood opens itself is read as the kernel resolves it alone.
- One module, `crates/brood-core/src/paths.rs`, holds both readings: `as_the_kernel` and
  `by_its_text`. Every other module calls it, `git::host_parent` among them.
- The checks of a start read within the budget of
  [API-host-folder-reads-bounded §2](API-host-folder-reads-bounded.md). Without that, a folder
  that hangs holds the start.
- A relative or empty `HOME` or XDG variable counts as unset for every folder found from it.

Forces:

- **One Workspace is not trusted with another's files.** The specification's threats say so,
  beyond what the user configured to share. G-30 installs from the copies into every Workspace.
- **The Definition of a local folder is the user's own.** An agent in the Workspace may write it.
  So a mount of the home there is no proof that the user chose it.
- **What a Workspace needs of the home is short.** It needs its own folder, the logins Brood gives,
  and git's configuration. Brood mounts the logins itself, and brings git's configuration in a
  volume of its own ([SEC-git-config-in-a-volume](SEC-git-config-in-a-volume.md)).
- **git's configuration folder may hold secrets.** git's `store` helper keeps passwords in
  `~/.config/git/credentials`, in plain text.
- **A container keeps its mounts.** A start of a container that exists changes none of them
  ([SEC-logins-host-or-none-chosen §5](SEC-logins-host-or-none-chosen.md)). A container created
  before the home's rule may mount the home.
- **Refusals stand before the engine**
  ([SEC-host-access-asked-each-start §5](SEC-host-access-asked-each-start.md)).
- **G-9 asks Brood to name what it does not act on.** A refusal names the mount and what to do.
- **An engine may bind either reading.** The engine test found both among the engines of CI. A new
  engine or version may change sides.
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
     [SEC-logins-host-or-none-chosen](SEC-logins-host-or-none-chosen.md). It keeps its owner.
   - The folder around it in the container belongs to the Workspace's remote user, by
     [SEC-logins-host-or-none-chosen §3](SEC-logins-host-or-none-chosen.md).
   - Never `gh`'s whole folder, nor its `config.yml`.
   - Never Claude Code's whole folder as one writable mount without the entries read-only over it.
   - The host's Claude Code folder as the base, writable, by
     [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md).
   - Each entry at the top of that base, read-only over it, but the shared state files, by the
     same ADR.
   - The seed of the host's plugins, read-only at `/brood/claude-plugins`, by the same ADR.
   - The Workspace's own folders under `claude.dataFolder`, by the same ADR.
   - Where the login of Claude Code is withheld, none: the volume of
     [OPS-claude-data-kept-per-workspace §8](OPS-claude-data-kept-per-workspace.md) is no host path.
   - A read-only bind of the copy of git's configuration under `brood/git`, on a container from
     before the volume ([SEC-git-config-in-a-volume §17](SEC-git-config-in-a-volume.md)).
   - The display's cookie under the state folder `brood`, by
     [SEC-host-display-only-where-asked](SEC-host-display-only-where-asked.md).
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
     [SEC-logins-host-or-none-chosen §1](SEC-logins-host-or-none-chosen.md):
     the one a variable names, and each default beside it.
   - A mount of the Definition that a logins ADR leaves out and names is not refused here.
5. **A container that exists.** Brood must refuse to start a container that has a mount from the
   host which clauses 1 to 4 do not let pass.
   - So is one created with `gh`'s whole folder, or Claude Code's whole folder, as an older Brood
     mounted them.
   - It holds for every start, of `brood up` and the API, whatever its source.
   - Brood must refuse before it starts the container or runs anything in it.
   - The message must name each such mount, and say that a rebuild applies this rule.
   - This holds in place of the mounts that a container keeps
     ([SEC-logins-host-or-none-chosen §5](SEC-logins-host-or-none-chosen.md)), for these mounts
     alone.
   - No such container starts until it is rebuilt.
6. **Nothing lifts it.** No choice of logins, trusted source, or `--allow-host-path` lifts this
   refusal. The refusals of other ADRs stand beside it.
7. **The host's `curl`.** Brood must take the `curl` that loads the copies only from a folder of
   `PATH` outside the home.
   - The file and the home compare by the kernel's reading of clause 2.
   - Where `HOME` is unset, empty, or no absolute path, Brood takes no `curl`.
   - Where none is left, the host has no `curl`, and the fallbacks of the copies hold:
     - the cached copy, by
       [OPS-programs-current-from-host-copies §8](OPS-programs-current-from-host-copies.md);
     - else Anthropic's installer for Claude Code, by
       [OPS-programs-current-from-host-copies §9](OPS-programs-current-from-host-copies.md);
     - else `gh` named missing, by
       [OPS-programs-current-from-host-copies §10](OPS-programs-current-from-host-copies.md).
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

- **The subfolder `config` of the Workspace's data folder for a withheld login** — an earlier text
  of clause 4 listed it among Brood's own mounts. It did not stand: since 2026-12-23 a withheld
  login of Claude Code gets the volume `brood-claude-<name>`, which is no host path.
- **Refuse the home with paths compared by their text** — an earlier decision held clauses 1, 3, 5,
  6, and 8 as they stand, and clause 4 without judging Brood's own binds by clauses 1 to 4. Its
  clause 2 compared paths "with `..` removed and every symbolic link resolved", and named no order
  of the two. Its `curl` counted a relative `HOME` as a folder. The code read the clause in two
  ways, and the home's rule removed each `..` by its text first. It did not stand: Kiri binds what
  the kernel resolves, so `<folder>/l/..` reached the home on Kiri.
- **Refuse the home, with only an unset or empty `HOME` counted as none** — the first decision on
  the home held the refusal as clauses 1 to 8 do. It took a relative `HOME` for a folder, named
  Brood's own folders out of the home but not the logins', and left a Definition's way to a login
  to a check of the logins. It did not stand: the home's rule runs before the logins and refused
  first every mount they would refuse, so release 0.9.1 removed that check. Out of the home, the
  home's rule alone then kept a Definition from a login's folder, and a relative `HOME` named a
  folder nobody chose.
- **The kernel's reading alone, also for a bound source** — Docker and Podman bind the text's
  reading. A source whose text names the home and whose kernel reading names the Workspace folder
  would pass.
- **Rewrite each bound source to the kernel's reading** — the engine would then bind one path, and
  one reading would do. It changes what a Definition binds on Docker and Podman. A user who reads
  the engine's inspect output finds another source than the Definition's.
- **The two readings in each module that judges a path** — what the code had. Each new check picks
  its own, and a fix of one misses the others.
- **Revise ARC-workspace-paths-and-clone-targets in place of this ADR** — that ADR decides where a
  Workspace lies, not what of the host it reaches. The maintainer named the home's ADR.
- **Leave the checks of a start outside the budget** — a folder that hangs holds the start, and the
  bound of a start's folder promises less than it says.
- **Leave it as it is** — the home's rule holds on every engine. The other checks keep their own
  readings, and the next copy drifts unseen.
- **Leave the home open** — nothing breaks. A Workspace under the host's logins with the home
  mounted chooses what every other Workspace installs, `gh` as root included.
- **Move the cache out of the home** — the cache would lie where no Workspace mounts. No folder of
  the host is out of reach of a Definition that may mount `/`. The settings, the display cookies,
  and the `curl` on `PATH` stay open.
- **Distrust the sum in the cache** — check each copy only against its release. It closes the
  offline way alone. Without network no copy could be installed, and a planted `curl` names its own
  sum.
- **Refuse only the home itself, and the folders that hold it** — `~` and `/home` fail, `~/bin` and
  `~/.config` pass. A Workspace then writes a `curl` on `PATH`, or the settings, through a folder
  below the home.
- **Refuse only under the host's logins** — a Workspace without them that writes `~/.local/bin`
  still plants a `curl`, and one that writes `~/.config` changes the trusted sources.
- **git's configuration mounted read-only by the Definition** — a first draft of the home's rule
  let it pass. The folder `git` may hold `credentials` in plain text. Brood brings a copy of its own
  instead ([SEC-git-config-in-a-volume](SEC-git-config-in-a-volume.md)).
- **Keep a container that exists as it is, and only name its mount** — nothing stops. A container
  from before the rule goes on reaching the cache, so the gap stays open until it is removed.
- **A list of folders of the home that are refused** — `~/.ssh`, `~/.aws`, and the cache. Each new
  tool adds a folder that the list lacks.

## Sources / Prior art

- [OPS-programs-current-from-host-copies](OPS-programs-current-from-host-copies.md), its clause 6,
  for the cache of the copies.
- [API-host-folder-reads-bounded](API-host-folder-reads-bounded.md), its clauses 2 and 4 and its
  *Out of scope*.
- [SEC-host-access-asked-each-start §4](SEC-host-access-asked-each-start.md), which mounts the
  resolved path it compared, and
  [SEC-host-access-asked-each-start §5](SEC-host-access-asked-each-start.md) for refusals before
  the engine.
- [SEC-engine-socket-kept-out §1](SEC-engine-socket-kept-out.md), which compares the socket with
  its links resolved.
- The engine test `a_mount_of_dots_after_a_link_into_the_home_never_binds_the_home` of
  `crates/brood-cli/tests/workspaces.rs`, commit a6001800, and its runs in CI on Docker, Podman,
  and Kiri.
- The commit a6001800, the home's rule by both readings, and the commits 1f7a9799, 97074bff, and
  431d64a4.
- The code read on 2026-12-26: `resolved` and `unfollowed` in `crates/brood-core/src/claude.rs`,
  `as_the_kernel` in `crates/brood-core/src/home.rs`, and `host_parent` in
  `crates/brood-core/src/git.rs`. Today `crates/brood-core/src/paths.rs` holds `as_the_kernel`,
  `by_its_text`, and `unfollowed`.
- The code read on 2026-12-24, at release 0.9.1, with the commits of
  `git log version/0.9.0..version/0.9.1`.
- POSIX.1-2017, *Pathname Resolution*: each link is followed where it stands, and `..` names the
  parent of what resolved so far. Recalled, not read again for this record.
- The Linux `path_resolution(7)` manual page, which says the same of the kernel. Recalled, not read
  again for this record.
- The Dev Container specification's `mounts` and `workspaceMount`:
  <https://containers.dev/implementors/json_reference/>.
- The XDG Base Directory Specification, for the folders of configuration, cache, and state:
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- git's lookup of its global configuration, `~/.gitconfig` and `$XDG_CONFIG_HOME/git/config`:
  <https://git-scm.com/docs/git-config#FILES>.
- git's `store` helper, which keeps credentials in `$XDG_CONFIG_HOME/git/credentials` or
  `~/.git-credentials`: <https://git-scm.com/docs/git-credential-store>.

## Consequences

- Positive: no mount of a Definition changes the copy from which another Workspace is installed,
  whatever its logins.
- Positive: no mount of a Definition reaches Brood's settings, trusted sources, or display cookies.
- Positive: one rule for every choice of logins and every source. A reader need not ask which
  logins a Workspace has to know what of the home it reaches.
- Positive: a planted `curl` in a folder of the home loads nothing.
- Positive: the home's rule holds on every engine, whichever reading it binds.
- Positive: every check of a start reads a host path by the same two readings. A fix of the rule is
  made once.
- Positive: the folder a clone goes to, the start preview, and Brood's own folders name the path
  the kernel opens.
- Positive: a folder that hangs gives a start's checks up within the start's budget (G-5, G-6).
- Positive: a relative `HOME` names no folder anywhere. Nothing works out a relative folder from
  it.
- Negative / trade-offs: each mount of `~/.ssh`, `~/.aws`, `~/.kube`, `~/.m2`, `~/.npm`,
  `~/.cargo`, `~/.gitconfig`, or a cache in the home stops the start. The user drops the mount or
  moves the folder out of the home. Brood's own copy of git's configuration takes the place of
  `~/.gitconfig`.
- Negative / trade-offs: a container created with such a mount no longer starts. The user rebuilds
  it, and its Definition then has to drop the mount. What lies only in that container is lost.
- Negative / trade-offs: a Workspace loses the host's SSH keys and cloud credentials by mount. An
  agent then pushes over HTTPS with the login of `gh`, or the user gives a key some other way.
- Negative / trade-offs: a shared build cache in the home, such as Maven's, is loaded anew in each
  Workspace, or kept in a volume.
- Negative / trade-offs: a project kept directly in the home, as `brood up ~`, does not start. Nor
  does one kept in `~/.config`, which holds Brood's own folder.
- Negative / trade-offs: a host whose only `curl` lies in the home gets no copy online. Claude Code
  then comes from the installer, and `gh` is named missing.
- Negative / trade-offs: Brood's own writable mounts of clause 4 still reach other Workspaces.
  `gh`'s `hosts.yml` is shared, with its `api_host`. Through it a Workspace can redirect each later
  token of the host's `gh` and its extensions, and of the other Workspaces'. It can also change the
  login that the others use. Claude Code's `.claude.json` and `history.jsonl` are shared too. A
  Workspace can enter an MCP server in `.claude.json`, a command that the host and every other
  Workspace with that login then start. The maintainer accepted both.
- Negative / trade-offs: the specification trusts a local folder's Definition as the user's own.
  This refuses part of what it says, by name, so the user still decides by changing it.
- Negative / trade-offs: a source whose two readings differ is refused more often. A Definition
  that binds `<folder>/l/..` with `l` out of the home may stop starting.
- Negative / trade-offs: the checks of the engine's socket, the clones' place, and the paths a Git
  URL asks for may refuse or ask where they did not.
- Negative / trade-offs: under a relative `HOME`, `--display` is refused, and `brood serve` keeps no
  file of its port.
- Negative / trade-offs: each read of the kernel's reading reads the host once per part. A start
  with many mounts reads more, within its budget.
- Follow-ups: a way to give a Workspace a folder of the home on purpose, such as a named permission
  for one start, if users ask for one.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- A table of cases at the seam of `crates/brood-core/src/paths.rs` decides both readings.
  - It holds `<folder>/l/..` with `l` a link, a missing part with a `..` after it, and a relative
    path.
- One table of cases there judges `<folder>/l/..` by the home's rule, as a clone target, and as the
  start preview's folder.
  - The home's rule refuses it. The clone target and the preview name the folder the kernel
    resolves.
- The unit tests of `crates/brood-core/src/home.rs` cover clauses 1 to 4 and 8:
  - a bind of each of `~`, `/home`, `/`, `~/bin`, `~/.ssh`, and `~/.m2`, refused with its reason;
  - such a mount in `workspaceMount`, and a volume of an absolute path;
  - a source refused by either reading: `<folder>/l/..` with `l` into the home, and `~/x/l/..`
    with `l` out of the home;
  - a source that is no absolute path, and a missing, empty, or relative `HOME`;
  - the Workspace folder, a mount in it, and each of Brood's own mounts, which pass;
  - a login's folder, which passes as left out only where both readings name it;
  - a Workspace folder that is the home, holds it, or meets Brood's own folders, refused.
- A unit test per check of a start decides its reading. The engine's socket
  (`crates/brood-core/src/socket.rs`) and the clones' place refuse by either reading. A Git URL
  asks for the path the kernel resolves (`crates/brood-core/src/host_access.rs`).
- A unit test per rule refuses a login's mount. The socket's and the clones' rules refuse it where
  a start is checked, the home's rule before the create.
- The tests of `crates/brood-core/src/workspace.rs` and `crates/brood-core/src/rebuild.rs` cover:
  - a start per source, a rebuild included, whose login's mount only the last check refuses, with
    no container created;
  - a mount of the home refused from every source under every choice of logins;
  - a container that binds the home refused from every source until rebuilt, and made anew by a
    rebuild without that mount.
- A test of `crates/brood-core/src/mount_rules.rs` holds a folder that a check reads, and finds the
  start given up within the bound.
- A table of cases at the seam of `crates/brood-core/src/xdg.rs` gives none for a relative or
  empty variable.
- The unit tests of `crates/brood-core/src/display.rs` find, under a relative `HOME`, no state
  folder and the refusal that names `HOME`, and no Wayland under a relative runtime folder.
- The unit tests of `crates/brood-core/src/host_copy.rs` take no `curl` from a folder of `PATH` in
  the home. They find the fallbacks of the copies then. They take none under a relative `HOME`.
- A test of `brood serve` (`crates/brood-cli/src/main.rs`) under a relative `HOME` finds no file of
  its port.
- Tests of the API (`crates/brood-api/tests/api.rs`) find the refusal of a start as an answer with
  the message and no field `logins`. They find that an empty or relative `HOME` lists no home.
- The engine test `a_mount_of_dots_after_a_link_into_the_home_never_binds_the_home` finds no
  engine of CI binding the home.
- A structural test of `crates/brood-core/src/paths.rs` finds `std::fs::canonicalize` in no source
  of `brood-core` but `paths.rs` and the read of a build context.

**Not mechanically decidable:** that a path a new check compares goes through `paths.rs` by the
right reading. The structural test sees a call of `canonicalize`, not a comparison by its text. The
review of a change that compares a host path checks it.
