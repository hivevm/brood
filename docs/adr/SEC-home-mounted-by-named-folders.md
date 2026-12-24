# SEC-home-mounted-by-named-folders: A Definition reaches the host user's home only through the Workspace folder and the logins

- **Status:** ⚪ superseded by [SEC-home-reached-by-named-folders](SEC-home-reached-by-named-folders.md)
- **Date:** 2026-12-22
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-api/`, `crates/brood-cli/`, `brood up`, `brood rebuild`, the start and the rebuild of a Workspace through the API, and the host's `curl` that loads the copies of Claude Code and `gh`

## Context

[OPS-programs-brought-from-host-copies §6](OPS-programs-brought-from-host-copies.md) keeps a
Workspace away from the cache of verified copies, `~/.cache/brood/claude` and `~/.cache/brood/gh`.
It lets one mount pass: a mount that holds the host user's whole home. The choice of logins judges
that one. Its *Consequences* name the gap that follows:

- A Workspace that binds the whole home under the host's logins can write the cache. That is the
  choice `host` for both programs, which `logins.default` gives a local folder by default.
- Offline, the SHA-256 that lies beside a cached file decides
  ([OPS-programs-brought-from-host-copies §8](OPS-programs-brought-from-host-copies.md)).
- Online, the host's `curl` may lie in a folder of the home on `PATH`, such as `~/bin` or
  `~/.local/bin`. A Workspace that writes there plants a `curl` that names the version and the sum.
- Either way one Workspace chooses what another installs, `gh` as root included.

The code holds the gap as the ADR describes it. `refuse_copy` in `crates/brood-core/src/claude.rs`
lets a mount that holds the home pass. `refuse_ways` in the same file refuses a way to the logins
only for a program whose login is not `host`
([SEC-logins-one-source-per-program §4](SEC-logins-one-source-per-program.md)). `Copies::of_host`
in `crates/brood-core/src/host_copy.rs` takes the first `curl` of the whole `PATH`.

The cache is not the only thing in the home that reaches another Workspace. The folder `brood` of
the host user's configuration holds the settings, the trusted sources, and `clones.json`. The
state folder `brood` holds the display cookies of other Workspaces
([SEC-host-display-for-workspace](SEC-host-display-for-workspace.md)). A login folder holds what
each Workspace under that login reads. Closing the cache alone leaves these open.

Forces:

- **One Workspace is not trusted with another's files.** The specification's threats say so, beyond
  what the user configured to share. G-34 and G-8 install from the copies into every Workspace.
- **The Definition of a local folder is the user's own.** The specification trusts it, and an agent
  in the Workspace may write it. So a mount of the home in a local folder's Definition is not
  proof that the user chose it.
- **What a Workspace needs of the home is short.** It needs its own folder, the logins Brood gives,
  and git's configuration. Brood mounts the logins itself. The sibling ADR
  [SEC-git-config-given-read-only](SEC-git-config-given-read-only.md), proposed, has Brood bring
  git's configuration as a snapshot in a folder of its own. So no Definition needs to mount it.
- **git's configuration folder may hold secrets.** `~/.config/git/credentials` is where git's
  `store` helper keeps passwords and tokens in plain text, beside the configuration.
- **A container keeps its mounts.** A start of a container that exists changes none of them
  ([SEC-logins-given-from-host §5](SEC-logins-given-from-host.md)). A container
  created before this decision may mount the home, and could go on writing the cache.
- **Refusals stand before the engine.** The logins, the cache, and a Git URL's host paths are all
  refused before any call to the engine
  ([SEC-host-access-asked-each-start §5](SEC-host-access-asked-each-start.md)).
- **G-11 asks Brood to name what it does not act on.** A refusal names the mount and what to do.

The maintainer decided on 2026-12-22 to refuse every way into the home but two named ones, for
every choice of logins, and to refuse the start of a container that has another until it is
rebuilt. It is enough that no mount of a Definition reaches another Workspace. Brood's own
writable mounts of clause 4 still do, as their ADRs say. A Workspace may still change the host
user's files that it is given, its own folder above all.

## Decision

We will refuse each mount of a Definition from the host in the host user's home, or holding it,
but for named folders.

1. **Refused.** Brood must refuse such a mount before any call to the engine.
   - It holds for the Definition's `mounts` and its `workspaceMount`.
   - It holds for every choice of logins, for a local folder and a Git URL alike.
   - It holds for each new container, of `brood up`, `brood rebuild`, and the API.
   - It holds for a Definition's mount of git's configuration, `~/.gitconfig` and `~/.config/git`,
     read-only or not.
   - A mount from the host is a bind, or a volume whose source is an absolute path, as
     [SEC-logins-given-from-host §4](SEC-logins-given-from-host.md) says.
   - So `~`, `/home`, `/var/home`, `/`, `~/bin`, `~/.local`, `~/.ssh`, and `~/.m2` are each refused.
2. **The home.** The home is the folder that `HOME` names.
   - Paths compare with `..` removed and every symbolic link resolved, the source's own included,
     as far as the path exists.
   - So a link `x` to `~/.gitconfig` in the Workspace folder, mounted as
     `${localWorkspaceFolder}/x`, is refused.
   - Brood must refuse a mount from the host whose source is no absolute path.
   - Where `HOME` is unset or empty, Brood must refuse each mount from the host.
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
   - The host's file `hosts.yml` of `gh` alone, writable, by the proposed
     [SEC-logins-given-from-host](SEC-logins-given-from-host.md). It keeps its owner.
   - The folder around it in the container belongs to the Workspace's remote user, by
     [SEC-logins-given-from-host §3](SEC-logins-given-from-host.md).
   - Never `gh`'s whole folder, nor its `config.yml`.
   - Never Claude Code's whole folder as one writable mount without the entries read-only over it.
   - The host's Claude Code folder as the base, writable, by the proposed
     [OPS-claude-data-kept-per-workspace](OPS-claude-data-kept-per-workspace.md).
   - Each entry at the top of that base, read-only over it, but the shared state files, by the
     same ADR.
   - The seed of the host's plugins, read-only at `/brood/claude-plugins`, by the same ADR.
   - The Workspace's own folders under `claude.dataFolder`, by the same ADR.
   - Where the login of Claude Code is withheld, the subfolder `config` of the Workspace's data
     folder alone, by the same ADR.
   - The snapshot of git's configuration under `brood/git`, by the proposed
     [SEC-git-config-given-read-only](SEC-git-config-given-read-only.md).
   - The display's cookie under the state folder `brood`, by
     [SEC-host-display-for-workspace](SEC-host-display-for-workspace.md).
   - Brood must refuse a Definition's mount of any of these sources, of one in them, and of one
     that holds them.
   - Brood must refuse a Definition's mount of the folder that `claude.dataFolder` names, of a
     folder in it, and of one that holds it, wherever it lies.
   - Brood must refuse a Definition's mount of a folder `brood` of the host user's, wherever it
     lies. So must it a folder in one, and one that holds one.
   - These are the folders `brood` of the configuration, the cache, the data, and the state.
   - A mount of the Definition that a logins ADR leaves out and names is not refused here.
5. **A container that exists.** Brood must refuse to start a container that has a mount from the
   host which clauses 1 to 4 do not let pass.
   - So is one created with `gh`'s whole folder, or Claude Code's whole folder, as an older Brood
     mounted them.
   - It holds for every start, of `brood up` and the API, whatever its source.
   - Brood must refuse before it starts the container or runs anything in it.
   - The message must name each such mount, and say that a rebuild applies this rule.
   - This holds in place of the mounts that a container keeps
     ([SEC-logins-given-from-host §5](SEC-logins-given-from-host.md)), for these mounts alone.
   - No such container starts until it is rebuilt.
6. **Nothing lifts it.** No choice of logins, trusted source, or `--allow-host-path` lifts this
   refusal. The refusals of other ADRs stand beside it.
7. **The host's `curl`.** Brood must take the `curl` that loads the copies only from a folder of
   `PATH` outside the home.
   - The file compares as clause 2 says.
   - Where `HOME` is unset or empty, Brood takes no `curl`.
   - Where none is left, the host has no `curl`, and the fallbacks of the copies hold:
     - the cached copy, by
       [OPS-programs-brought-from-host-copies §8](OPS-programs-brought-from-host-copies.md);
     - else Anthropic's installer for Claude Code, by
       [OPS-programs-brought-from-host-copies §9](OPS-programs-brought-from-host-copies.md);
     - else `gh` named missing, by
       [OPS-programs-brought-from-host-copies §10](OPS-programs-brought-from-host-copies.md).
8. **Named.** The refusal must name the Definition, the mount's source and target, and the reason.
   - The reasons are: in the home, holds the home, no absolute path, or no `HOME`.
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
- a Feature's mounts, whose binds of a host path are refused already
  ([API-subset-grown-by-accepted-adrs §11](API-subset-grown-by-accepted-adrs.md)).

## Latitude

None.

## Alternatives considered

- **Leave it as it is** — nothing breaks. A Workspace under the host's logins with the home
  mounted chooses what every other Workspace installs, `gh` as root included.
- **Move the cache out of the home** — the cache would lie where no Workspace mounts. No folder of
  the host is out of reach of a Definition that may mount `/`. The settings, the
  display cookies, and the `curl` on `PATH` stay open.
- **Distrust the sum in the cache** — check each copy only against its release. It closes the
  offline way alone. Without network no copy could be installed, and a planted `curl` names its own
  sum.
- **Refuse only the home itself, and the folders that hold it** — `~` and `/home` fail,
  `~/bin` and `~/.config` pass. A Workspace then writes a `curl` on `PATH`, or the settings,
  through a folder below the home.
- **Refuse only under the host's logins** — the gap needs the host's logins today. A Workspace
  without them that writes `~/.local/bin` still plants a `curl`, and one that writes `~/.config`
  changes the trusted sources.
- **git's configuration mounted read-only by the Definition** — a first draft of this ADR let it
  pass. The folder `git` may hold `credentials` in plain text. Brood brings a snapshot of its own
  instead ([SEC-git-config-given-read-only](SEC-git-config-given-read-only.md), proposed).
- **Keep a container that exists as it is, and only name its mount** — nothing stops. A container
  from before the decision goes on reaching the cache, so the gap stays open until it is removed.
- **A list of folders of the home that are refused** — `~/.ssh`, `~/.aws`, and the cache. Each new
  tool adds a folder that the list lacks.

## Sources / Prior art

- [OPS-programs-brought-from-host-copies](OPS-programs-brought-from-host-copies.md), its clause 6
  and the gap its *Consequences* name.
- [SEC-logins-given-from-host §4](SEC-logins-given-from-host.md), proposed, for the mount from the
  host and the refusal of ways to a login.
- [SEC-host-access-asked-each-start](SEC-host-access-asked-each-start.md), for refusals before the
  engine and for what a permission does not lift.
- The code read on 2026-12-22: `refuse_copy` and `refuse_ways` in
  `crates/brood-core/src/claude.rs`, `Copies::of_host` in `crates/brood-core/src/host_copy.rs`,
  and `state_dir` in `crates/brood-core/src/display.rs`.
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
  whatever its logins. The gap that OPS-programs-brought-from-host-copies names closes.
- Positive: no mount of a Definition reaches Brood's settings, trusted sources, or display cookies.
- Positive: one rule for every choice of logins and every source. A reader need not ask which
  logins a Workspace has to know what of the home it reaches.
- Positive: a planted `curl` in a folder of the home loads nothing.
- Negative / trade-offs: this breaks Definitions that start today. Each mount of `~/.ssh`, `~/.aws`,
  `~/.kube`, `~/.m2`, `~/.npm`, `~/.cargo`, or a cache in the home stops the start. The user drops
  the mount or moves the folder out of the home.
- Negative / trade-offs: a Definition that mounts `~/.gitconfig` stops starting too. Brood's own
  snapshot of git's configuration takes its place.
- Negative / trade-offs: a container created with such a mount no longer starts. The user rebuilds
  it, and its Definition then has to drop the mount. What lies only in that container is lost.
- Negative / trade-offs: a Workspace loses the host's SSH keys and cloud credentials by mount. An
  agent then pushes over HTTPS with the login of `gh`, or the user gives a key some other way.
- Negative / trade-offs: a shared build cache in the home, such as Maven's, is now loaded anew in
  each Workspace, or kept in a volume.
- Negative / trade-offs: a project kept directly in the home, as `brood up ~`, no longer starts.
  So does one kept in `~/.config`, which holds Brood's own folder.
- Negative / trade-offs: a host whose only `curl` lies in the home gets no copy online. Claude Code
  then comes from the installer, and `gh` is named missing.
- Negative / trade-offs: Brood's own writable mounts of clause 4 still reach other Workspaces.
  `gh`'s `hosts.yml` is shared, with its `api_host`. Through it a Workspace can redirect each later
  token of the host's `gh` and its extensions, and of the other Workspaces'. It can also change
  the login that the others use.
  Claude Code's `.claude.json` and `history.jsonl` are shared too. A Workspace can enter an MCP
  server in `.claude.json`, a command that the host and every other Workspace with that login then
  start. The maintainer accepted both.
- Negative / trade-offs: the specification trusts a local folder's Definition as the user's own.
  This refuses part of what it says, by name, so the user still decides by changing it.
- Follow-ups: a way to give a Workspace a folder of the home on purpose, such as a named permission
  for one start, if users ask for one.
- Follow-ups: the comment on `refuse_copy` that lets a mount of the home pass, and the citation of
  clause 6 that comes with it, change with the code.

## Enforcement

Each test cites this ADR with a `Verifies:` marker. Tickets write them; none exists yet.

- A unit test of `brood-core` refuses a bind of each of `~`, `/home`, `/`, `~/bin`, `~/.ssh`, and
  `~/.m2`. It does so under each choice of logins, `host` among them.
- A unit test refuses such a mount in `workspaceMount` too, and for the Definition of a Git URL.
- A unit test refuses a source with `..` or a symbolic link that leads into the home.
- A unit test refuses a source that is no absolute path, and each bind from the host without
  `HOME`.
- A unit test lets pass the Workspace folder, a mount below it, and each of Brood's own mounts.
- A unit test refuses a Definition's mount of each folder of clause 4, and of the data folder.
- A unit test refuses a Workspace folder that is the home, holds it, or holds the folder `brood`.
  It refuses one that lies in or holds the folder `claude.dataFolder` names.
- A unit test refuses a mount of `~/.gitconfig` and of `~/.config/git`, read-only and writable.
- A unit test refuses the start of a container that mounts the home. Its message names the mount
  and the rebuild.
- A unit test starts a container whose only mounts from the home are the Workspace folder and
  Brood's own mounts.
- A unit test of `host_copy` takes no `curl` from a folder of `PATH` in the home. It takes one that
  lies outside, and none where `HOME` is unset.
- A unit test of `host_copy` finds the fallbacks of the copies where the only `curl` lies in the
  home.
- A test of the API finds the refusal of a start as an answer with the message and no field
  `logins`.
- A test checks that no call to the engine happens before such a refusal.
