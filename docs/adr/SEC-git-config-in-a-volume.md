# SEC-git-config-in-a-volume: Each new Workspace gets a git configuration, chosen at its start among the host's and git profiles, written by Brood into a volume of its own and mounted read-only, with `gh` as git's credential helper for GitHub

- **Status:** 🟢 accepted
- **Date:** 2026-12-23
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood/git` in the host user's configuration, the volume `brood-git-<name>` of a Workspace, the keys `git.*` of `brood/settings.json`, every command that creates, starts, rebuilds, or removes a Workspace

## Context

G-31 asks that a new Workspace get a git configuration, the host's, that of a git profile, or
none, as the user chooses in the settings or at the start. The Workspace reads it and never
changes it. Where it gets the login of `gh`, git uses that login for GitHub. G-30 names the logins
of Claude Code and `gh`, and G-40 the settings. G-5 and G-6 start a Workspace from a local folder
and from a Git URL. Q-4 asks that `brood` work with Docker, rootful and rootless Podman, and Kiri
on Linux hosts, where an engine may enforce SELinux.

Before 2026-12-22, Brood gave a Workspace no git configuration. A commit had no `user.name` and no
`user.email`, and `git push` over HTTPS did not find the token of `gh`, although Brood mounts the
host's `hosts.yml` of `gh` alone in `/brood/gh`
([SEC-logins-host-or-none-chosen §3](SEC-logins-host-or-none-chosen.md)).

An earlier decision, of 2026-12-22, gave each new Workspace a copy of the host's configuration or
of a git profile's. Brood wrote the copy into folders under `brood/git` on the host, of mode `0700`
with files of mode `0600`, and bound them read-only into the container. Two consequences of the
host bind stood against other decisions:

- **Another UID.** A container user whose UID differs from the host user's cannot read the copy.
  This is a Git URL's Workspace in the volume, a rootless engine, or a CI runner whose user is 1001.
  git then fails on every command. The review of ticket 09 of home-gh-git left it to the maintainer
  (hand-off of #112, 936ae4b0).
- **SELinux.** The copy is a bind of a host path. So every Workspace with git's configuration is
  created with `label=disable` where the engine reports SELinux, a Git URL's in the volume too
  ([SEC-selinux-off-and-no-relabel §1](SEC-selinux-off-and-no-relabel.md)). That Workspace kept
  SELinux's separation before (its clause 3). The choice of git is `host` unless the user says
  otherwise, so that case held almost never. The hand-off of release 0.9.0 (3acf7ab6) found that
  clause 2 of that ADR does not list the copy among the binds it counts.

Claude Code's data met the same two forces in #113, and answered them with a volume: a Workspace
without the login keeps its data in the volume `brood-claude-<name>`, which keeps SELinux and goes
to the remote user ([OPS-claude-data-kept-per-workspace §8](OPS-claude-data-kept-per-workspace.md)).
Brood removes such a volume only where its label marks it as its own (`remove` in
`crates/brood-core/src/own_volume.rs`). A Git URL is cloned by a short-lived helper container
that mounts the volume `dc-projects`
([ARC-git-urls-cloned-by-helper §1](ARC-git-urls-cloned-by-helper.md)). Brood reads that
Definition through the engine's archive API
([ARC-git-urls-cloned-by-helper §5](ARC-git-urls-cloned-by-helper.md)), and `Backend::upload` in
`crates/brood-core/src/docker.rs` writes a tar archive into a container the same way.

Forces:

- **Identity is the user's, and it differs by repository.** Work and private repositories commit
  under different names and addresses.
- **A writable git configuration runs code on the host.** `core.fsmonitor`, `core.pager`,
  `credential.helper`, an alias with `!`, and `core.hooksPath` each name a program that git runs.
  The specification trusts a Workspace with nothing beyond itself (*Threats & Forbidden Actions*).
- **The host's file names the host's programs.** A host's `credential.helper` may be `osxkeychain`,
  `manager`, or `!/usr/bin/gh auth git-credential`. Inside a Workspace the program is missing or
  lies elsewhere. `core.excludesFile` and `include.path` may name files of the host's home.
- **A file bind goes stale.** `git config --global` writes by a lock file and a rename. A bind of
  the single file `~/.gitconfig` keeps the old inode until the container starts again.
- **The host's folder of git holds a secret beside the configuration.** `git credential-store`
  keeps tokens in plain text in `$XDG_CONFIG_HOME/git/credentials` and `~/.git-credentials`
  ([git-credential-store(1)](https://git-scm.com/docs/git-credential-store)).
- **git reads its system and global configuration from places a variable can name.** Since git
  2.32, `GIT_CONFIG_SYSTEM` takes the place of `/etc/gitconfig`. `GIT_CONFIG_GLOBAL` takes the place
  of both `~/.gitconfig` and `$XDG_CONFIG_HOME/git/config`. A missing file of an `include.path` is
  skipped without an error.
- **The global file is written in a Workspace.** Many Definitions run
  `git config --global --add safe.directory <folder>` in a lifecycle command. A read-only global
  file makes that command fail, and the start with it.
- **A configuration can come through the environment.** `GIT_CONFIG_COUNT` with
  `GIT_CONFIG_KEY_<n>` and `GIT_CONFIG_VALUE_<n>`, since git 2.31, adds pairs that win over every
  file and lose to `git -c` ([git-config(1)](https://git-scm.com/docs/git-config)).
- **Credential helpers accumulate.** Each `credential.helper` that matches a URL is added to a list.
  An empty value resets the list ([gitcredentials(7)](https://git-scm.com/docs/gitcredentials)).
- **A mount cannot change later.** The engine sets the mounts of a container when it creates it. The
  logins keep their choice on a label for a start again and a rebuild
  ([SEC-logins-host-or-none-chosen §5](SEC-logins-host-or-none-chosen.md)).
- **A named volume is no host path.** The engine gives it a label that a container reads, so a
  container that mounts it keeps SELinux's separation
  ([SEC-selinux-off-and-no-relabel §1](SEC-selinux-off-and-no-relabel.md)).
- **A mode readable by all is needed for any UID.** Brood does not know the remote user's UID
  before the container starts, and under a rootless engine the container's root is the host user.
- **What git reads may hold a token.** The host's configuration may hold one in a URL of
  `url.<base>.insteadOf`. A file readable by all in the container gives it to each user there.
- **Containers exist with the old bind.** Their mounts cannot change, and their users rely on them.

The maintainer decided on 2026-12-22, and these decisions stay:

- A git profile holds a name, an address, and optionally a signing key, entered in a form of the
  settings. Brood writes the git configuration of the profile itself.
- Other settings of git come from the host's configuration, which the profile's file includes.
- Without a choice, a Workspace gets the host user's own configuration.
- The choice is made at the start, for a local folder and a Git URL alike.
- Brood mounts the configuration read-only, and a Workspace never writes the host's.
- Where `gh`'s login is mounted, git uses `gh` as its credential helper for GitHub.
- Brood sets `gpg.format` beside `user.signingKey`. Signing stays off unless the user turns it on.

The human decided on 2026-12-23, in a design revision of that day:

- git's configuration goes into a volume of the Workspace's own, which Brood writes anew before
  each start, mounted read-only. Any UID reads it, and a Workspace without other host binds keeps
  SELinux's separation. The modes `0755` and `0644` under a host folder of mode `0700`, and the
  status quo with its limits named, were declined.
- In the volume, each folder has the mode `0755` and each file `0644`. No copy lies under
  `brood/git` on the host for a new container.
- A change of a git profile or of the host's files reaches a Workspace only at its next start.
- A container created with the old bind keeps working until its rebuild, which moves it to the
  volume.
- `brood rm` removes the volume with the Workspace, without asking.

## Decision

We will give each new Workspace a git configuration chosen at its start, the host's or a git
profile's, in a volume of its own. Brood writes the volume before each start and mounts it
read-only. It sets git's credential helper for GitHub through the environment.

1. **The host's git configuration.** It is what git on the host reads as global, in git's own
   order:
   - the file `config` of the folder `git` under `$XDG_CONFIG_HOME`, else under `~/.config`;
   - the file `~/.gitconfig`;
   - the files `ignore` and `attributes` of that folder `git`.

   Brood must never read `credentials` of that folder, nor `~/.git-credentials`.
2. **Choice.** A choice of git is one word: `host`, `none`, or the name of a git profile.
   - The call chooses first: `brood up --git <choice>`, `brood rebuild --git <choice>`, and the
     API's field `git` of a start or a rebuild.
   - Without a choice of the call, the setting `git.default` chooses. Unset, it is `host`.
   - This holds for a local folder and a Git URL alike, cloned into the volume or a host folder.
   - A rebuild without a choice must keep the choice of the old container's label.
   - A rebuild of a container without that label gets the choice of a new Workspace.
   - Brood must refuse a choice other than `host` and `none` that names no git profile, by its name.
3. **Git profiles.** The setting `git.profiles` maps each git profile's name to an object.
   - [API-settings-file-with-program-keys](API-settings-file-with-program-keys.md)
     lists `git.default` and `git.profiles` among the keys of the settings file.
   - The object holds `name` and `email`, and optionally `signingKey`.
   - A name of a git profile has 1 to 32 characters out of `a-z`, `0-9`, and `-`.
   - A name starts with a letter, and is neither `host` nor `none`.
   - Brood must refuse an empty `name` or `email`, and a value with a control character.
   - A `signingKey` is an OpenPGP key ID or fingerprint, or an SSH public key.
   - Brood must refuse a `signingKey` that holds a private key.
   - Brood must refuse a `git.default` other than `host` and `none` that names no git profile.
4. **Apart from GitHub.** The settings of git and of GitHub must stay apart.
   - No key `git.*` may name a login or `gh`.
   - No key of the logins or of GitHub may name a git profile.
   - The web UI's settings must show git in a section of its own, apart from GitHub's.
   - A change of one section must leave the other as it is.
5. **The volume.** Each Workspace created with a choice other than `none` has the volume
   `brood-git-<name>`, after its name.
   - Brood must create the volume before the container, where it is missing.
   - Brood must give it the label `brood.source`, the Workspace's source, as
     [OPS-claude-data-kept-per-workspace §3](OPS-claude-data-kept-per-workspace.md) labels its
     volume.
   - Brood must take up a volume of that name only where it carries that label. It writes the
     volume anew, so a label of another source does not matter.
   - Brood must refuse a volume of that name without the label, before the engine pulls, builds,
     or creates anything. The refusal names the volume. Brood writes nothing into it.
   - For the choice `none`, Brood creates no volume.
6. **What the volume holds.** Before Brood starts the container, Brood must write the volume anew.
   - This holds at the container's creation, at its rebuild, and at each start of it while it is
     stopped.
   - Brood writes nothing into the volume of a running container.
   - The folder `host` holds a copy of each file of clause 1 that exists on the host: `config`,
     `gitconfig`, `ignore`, and `attributes`.
   - It holds a file `system` that Brood writes.
   - `system` first includes `/etc/gitconfig`, the image's own system file, which git skips where
     it is missing.
   - Then `system` sets `core.excludesFile` and `core.attributesFile` to the copies, where they
     exist.
   - Then `system` includes `/brood/git/host/config`, then `/brood/git/host/gitconfig`.
   - After each write, no content of a host file that the host no longer has may stay in the
     volume.
7. **A git profile's file.** For a git profile, the volume also holds the file `profile/config`.
   - Brood must write it with the rest of the volume, from the settings as they are at that time.
   - The file first includes `/brood/git/host/system`.
   - Then it sets `user.name` and `user.email` from the git profile.
   - With an OpenPGP key, it sets `user.signingKey` to the key, and `gpg.format` to `openpgp`.
   - With an SSH key, it sets `user.signingKey` to `key::<key>`, and `gpg.format` to `ssh`.
     git reads a key without `key::` as a path, unless it begins with `ssh-`.
   - Brood must not set `commit.gpgSign` or `tag.gpgSign`. The user signs with `-S`, or by a
     configuration of their own.
   - The volume must hold no file of a git profile that the container's choice does not name.
8. **Readable by each user.** In the volume, each folder must have the mode `0755`, and each file
   the mode `0644`.
   - So each user of the container reads it, whatever its UID.
   - Brood must write the volume through the engine, never through a path of the host.
   - Brood must not print, log, or send through the API the content of a copy.
   - Where a write fails, the start must fail, naming the volume and the cause, not the content.
9. **Mounted read-only at the system level.** Brood must mount the volume read-only at
   `/brood/git`, and set the variable `GIT_CONFIG_SYSTEM` in the container:
   - For `host`, `GIT_CONFIG_SYSTEM` names `/brood/git/host/system`.
   - For a git profile, `GIT_CONFIG_SYSTEM` names `/brood/git/profile/config`.
   - For `none`, Brood adds no mount and sets no `GIT_CONFIG_SYSTEM`.
   - Brood must not set `GIT_CONFIG_GLOBAL`. The global file stays the container's own, in the
     remote user's home, and `git config --global` writes it there.
   - So a global or a repository's setting in the Workspace wins over the host's and the git
     profile's.
   - This is Brood's own mount. No permission of the host's access is asked for it.
   - The volume is no host path. So it adds no bind that
     [SEC-selinux-off-and-no-relabel §2](SEC-selinux-off-and-no-relabel.md) counts. A Workspace
     without other host binds keeps SELinux's separation with it.
   - So the list of that clause 2 stays as it is. No new container gets a bind of `brood/git`.
   - A container from before keeps its bind until its rebuild, by clause 17. That clause 2 counts
     every bind a container is created with, and so counted that bind at its creation.
10. **Conflicts.** `brood up` must refuse before any call to the engine, naming the cause and
    `--git none`:
    - where the Definition's `containerEnv` or `remoteEnv` sets `GIT_CONFIG_SYSTEM` or
      `GIT_CONFIG_NOSYSTEM`;
    - where a mount of the Definition lies at `/brood/git`, in it, or around it.

    Neither refusal holds for the choice `none`.
11. **GitHub's helper.** Where the Workspace gets `gh`'s login, Brood must set git's credential
    helper for GitHub through the container's environment.
    - It sets `GIT_CONFIG_COUNT` to `4`, with `GIT_CONFIG_KEY_<n>` and `GIT_CONFIG_VALUE_<n>`.
    - For `https://github.com` and for `https://gist.github.com`, the pairs are these:
      - `credential.<url>.helper` with an empty value, which drops the helpers before it;
      - `credential.<url>.helper` with the value `!gh auth git-credential`.
    - This holds for each choice of git, `none` included.
    - Brood must write the helper into no file.
    - Without `gh`'s login, Brood must set none of these variables.
    - `brood up` must refuse a Definition whose `containerEnv` or `remoteEnv` sets one of them,
      where Brood sets them. The refusal names the cause.
12. **Kept.** The label `brood.git` on the container must name the choice it was created with.
    - A start of an existing container changes no mount and no variable.
    - Where the call asks an existing container for another choice, the phase `not-applied` must
      name it, with how to start anew.
    - Brood must refuse a start or a rebuild of a container whose label `brood.git` is no choice.
      The refusal names the label, its text, and `brood rm <name>`.
    - Brood must refuse a start of a container whose label names a git profile that is gone. It
      must refuse such a rebuild without a choice too.
    - That refusal must name `brood rebuild <name> --git <choice>`.
    - Brood must allow such a rebuild whose call names a choice. The new container gets that choice,
      and the label names it.
    - A change of a git profile or of the host's files reaches a Workspace with the volume only at
      its next start. A running Workspace with the volume keeps what it was started with.
    - A container from before sees each write of clause 17 while it runs.
13. **Rebuilt.** A rebuild must write the volume anew for the new container's choice.
    - Where the new choice is `none`, Brood must remove the volume after the old container is
      removed.
14. **Removed with the Workspace.** Removing a Workspace must remove its volume, without asking.
    - This holds for `brood rm`, and for the API's removal and so the web UI's.
    - Brood must remove the volume only after the container is removed.
    - Brood must remove it only where it carries the label of clause 5. A volume of that name
      without the label is none of Brood's, and stays.
15. **Git profiles removed.** Brood must refuse to remove a git profile that `git.default` names.
    It must refuse to remove one that a container's label names too, running or not.
16. **Never written by a Workspace.** No mount of this ADR may be writable.
    - The Workspace must never mount the volume writable.
    - Brood must not write the host's own files of clause 1.
    - Brood must not mount another Workspace's volume, nor the folder `brood/git` whole.
17. **Containers from before.** A container created with a read-only bind of `brood/git/host`
    keeps that bind, and Brood must start it.
    - Brood tells such a container by a mount whose source lies under `brood/git`.
    - Such a bind lies in the folder `brood`, which
      [SEC-home-via-workspace-and-logins §4](SEC-home-via-workspace-and-logins.md) keeps from every
      Workspace. It passes only as Brood's own mount, by that clause.
    - Such a bind is a host path. Its container kept `label=disable` where the engine reports
      SELinux, as [SEC-selinux-off-and-no-relabel §7](SEC-selinux-off-and-no-relabel.md) keeps
      what a container was created with.
    - Before each start of such a container, Brood must write the folder `brood/git/host` anew,
      with the files of clause 6, under `$XDG_CONFIG_HOME`, else under `~/.config`.
    - Where its label names a git profile, Brood must write `brood/git/<name>/config` too, as
      clause 7 says.
    - Each such folder has the mode `0700`, and each file the mode `0600`.
    - Brood must write each such file by a rename.
    - Brood must remove the folder `brood/git/<name>` with the git profile.
    - Brood must write no folder under `brood/git` for a new container.
    - A rebuild makes such a container anew with the volume of clause 5.
18. **In the web UI.** The settings must offer a form for each git profile: name, address, and
    signing key.
    - The settings must offer the choice of `git.default`.
    - The settings of git must say that a change reaches a Workspace at its next start.
    - The start form must offer the choice of git, for a local folder and a Git URL alike.
    - The start form must name no choice where the user changes none, so that clause 2 decides.
    - Where the web UI starts a Workspace again, it names the choice of the old container.

**Out of scope:**

- a private signing key, and an agent of GnuPG or SSH in the Workspace;
- what the host's configuration includes beyond clause 1, `includeIf` among it, and files it names
  in the host's home;
- credential helpers for a host but GitHub, GitHub Enterprise included;
- a token that the host's configuration holds itself, such as in a URL of `url.<base>.insteadOf`;
- `~/.ssh` and git over SSH;
- git older than 2.32 in the image;
- a configuration for one repository, and one read from a repository;
- a start of the container by the engine or by the user outside Brood, which writes nothing;
- the folder `brood/git` that containers from before leave behind once they are gone;
- a container without the label `brood.git`, which keeps its mounts and gets no git configuration
  until a rebuild.

## Latitude

- How Brood writes the volume through the engine. A short-lived helper container that mounts the
  volume writable, and the archive upload of `Backend::upload`, is one way. The helper must mount
  no host path, and the Workspace's container never writes the volume. This choice needs no ADR.
- How no old content stays (clause 6): an empty file in place of one the host no longer has, or a
  volume emptied before the write. This choice needs no ADR.

## Alternatives considered

- **A read-only bind of a copy on the host** — an earlier decision, of 2026-12-22. Brood wrote the
  host's configuration and each git profile's file into folders under `brood/git` on the host, of
  mode `0700` with files of mode `0600`, each by a rename. It bound them read-only into each new
  container, and a change of a git profile reached running Workspaces through the bind. It did not
  stand: a container user of another UID than the host user's cannot read the copy, and git fails
  on every command. Each Workspace with git's configuration binds a host path, and loses SELinux's
  separation, a Git URL's in the volume too. Clause 17 keeps that bind for containers from before.
- **The modes `0755` and `0644` under a host folder of mode `0700`** — another UID reads the copy
  through the bind. It stays a bind of a host path, so each Workspace with git loses SELinux's
  separation, a Git URL's in the volume too. The human declined it.
- **The status quo, with its limits named** — no change. git fails for each container user of
  another UID, and SELinux guards almost no Workspace. The human declined it.
- **A relabel of the host's copy with `:z`** — the copy keeps the bind and SELinux. It gives the
  copy the label every container on the host reads, against
  [SEC-selinux-off-and-no-relabel §5](SEC-selinux-off-and-no-relabel.md).
- **A copy on the host per Workspace, owned by the remote user** — Brood does not know the remote
  user's UID before the start, and a `chown` on the host to another UID needs root. It stays a host
  bind.
- **A volume owned by the remote user, as the ticket first worded it** — a `chown` after the start
  is the way of [OPS-claude-data-kept-per-workspace §8](OPS-claude-data-kept-per-workspace.md).
  The modes of clause 8 let each UID read without it, and a lifecycle command that runs git before
  the `chown` reads the volume too.
- **The files in the container's own layer, uploaded before each start** — no volume and no helper.
  The Workspace's root could change them, and the human keeps that no Workspace writes its git
  configuration.
- **The volume mounted writable, written by Brood in the running container** — no helper. Each
  process of the Workspace could then rewrite what git runs, the helper among it.
- **A live update of each running Workspace's volume when a git profile changes** — the old
  behaviour of the bind. Brood would write into volumes of running containers at each change of
  the settings. The human chose the next start.
- **A refusal of containers from before until a rebuild, as
  [OPS-claude-data-kept-per-workspace §12](OPS-claude-data-kept-per-workspace.md) refuses its
  own** — no copy on the host stays. The human chose that they keep working.
- **Ask at `brood rm` whether to keep the volume, as for Claude Code's data** — the volume holds
  only what Brood writes from the host and the settings, nothing of the user's. The human chose to
  remove it without asking.
- **Supersede SEC-selinux-off-and-no-relabel too** — its clause 2 counts every bind a container is
  created with, and no new container gets a bind of `brood/git`. A container from before keeps what
  it was created with (its clause 7), and that clause 2's "every bind" counted its bind of
  `brood/git`. So its list needs no new entry, as clause 9 says.
- **The configuration through the environment alone** — no file and no mount. The pairs of
  `GIT_CONFIG_COUNT` cannot name the files `ignore` and `attributes`, and each value would stand in
  the container's inspect.

Of the alternatives that earlier decision weighed, these stay, with why not:

- **Bind the host's configuration as it is** — the single file `~/.gitconfig` goes stale at the
  host's next `git config --global`. The folder `~/.config/git` carries `credentials` along.
- **Bind the host's files writable** — a Workspace then chooses what the host's next `git` runs.
- **A git profile as a whole file the user edits** — the user writes git's syntax, the settings
  cannot check it, and the maintainer chose a form.
- **A git profile that stands alone, without the host's** — the aliases, ignore rules, and settings
  of the host would be missing in each Workspace of a git profile.
- **Git's configuration only for a Git URL the user trusts** — the maintainer chose the same rule
  for both: a name and an address are no secret.
- **`GIT_CONFIG_GLOBAL` in place of `GIT_CONFIG_SYSTEM`** — the global file is read-only then, and
  each `git config --global --add safe.directory` of a lifecycle command fails its start.
- **The system file without the image's `/etc/gitconfig`** — a setting the image makes for all its
  users, such as a filter of Git LFS, would vanish.
- **A bind at the container's `~/.gitconfig`** — the remote user's home differs by image, an image's
  own file collides, and a single file goes stale.
- **The helper written into the git profile's file, or `gh auth setup-git` in the container** — a
  file holds the helper also where `gh`'s login is withheld, and outlives a login withheld at a
  rebuild.
- **No reset before the helper** — each push to GitHub runs a host's `osxkeychain` or `manager`
  first, which fails in a Workspace.

## Sources / Prior art

- git-config(1), *ENVIRONMENT*: `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, and `GIT_CONFIG_COUNT`
  with its pairs win over every file and lose to `git -c` — <https://git-scm.com/docs/git-config>,
  and the manual of git 2.56.1, read on 2026-12-22.
- git-config(1), `user.signingKey`: with `gpg.format = ssh`, a public key stands as `key::<key>` —
  <https://git-scm.com/docs/git-config#Documentation/git-config.txt-usersigningKey>, read on
  2026-12-22.
- gitcredentials(7): an empty `credential.helper` resets the list of helpers —
  <https://git-scm.com/docs/gitcredentials>, read on 2026-12-22.
- git-credential-store(1): the plain-text files `~/.git-credentials` and
  `$XDG_CONFIG_HOME/git/credentials` — <https://git-scm.com/docs/git-credential-store>.
- The trials with git 2.56.1 of 2026-12-22, for the earlier decision: the four pairs of clause 11
  drop a host's helpers for `github.com`, and `GIT_CONFIG_SYSTEM` naming a read-only file leaves
  `git config --global` writable and winning.
- GitHub CLI, `gh auth setup-git` — <https://cli.github.com/manual/gh_auth_setup-git>.
- Visual Studio Code Dev Containers copy the host's `~/.gitconfig` into the container at its start —
  <https://code.visualstudio.com/remote/advancedcontainers/sharing-git-credentials>.
- [OPS-claude-data-kept-per-workspace §8](OPS-claude-data-kept-per-workspace.md), the volume of a
  Workspace's own that keeps SELinux, and its label of clause 3.
- [ARC-git-urls-cloned-by-helper](ARC-git-urls-cloned-by-helper.md), the helper container that
  mounts a volume, and the engine's archive API.
- [SEC-selinux-off-and-no-relabel](SEC-selinux-off-and-no-relabel.md), whose Context says that a
  named volume carries a label a container reads.
- Not verified on an engine: that each of Docker and Podman takes an archive upload into a helper
  container that was created and not started. The Latitude leaves the way open.

## Consequences

- Positive: a container user of any UID reads git's configuration: a Git URL's Workspace in the
  volume, a rootless engine, a CI runner.
- Positive: a Workspace without other host binds keeps SELinux's separation, a Git URL's in the
  volume among them (Q-4, Q-1).
- Positive: no copy of the host's configuration lies under `brood/git` for a new container.
- Positive: a commit in a Workspace carries the chosen name and address, and `git push` over HTTPS
  to GitHub uses `gh`'s login without an option, where it is given.
- Positive: no Workspace can change the host's git configuration, nor its own copy.
- Positive: `git credential-store`'s tokens on the host stay out of every Workspace.
- Negative / trade-offs: a change of a git profile or of the host's files reaches a Workspace only
  at its next start. The earlier bind on the host reached running Workspaces.
- Negative / trade-offs: each Workspace with git has one more volume, and each start writes it,
  which costs a helper container's time.
- Negative / trade-offs: each user of the container reads the copy. A token in the host's
  configuration reaches each of them, not the remote user alone.
- Negative / trade-offs: the copy lies in the engine's storage on the host, and an engine's own
  `volume rm` of it fails while the container exists.
- Negative / trade-offs: a container from before keeps its bind and loses SELinux's separation
  until its rebuild. Brood keeps the code of the host's copy for it.
- Negative / trade-offs: `git config --system` fails in a Workspace with a configuration, and git
  older than 2.32 ignores `GIT_CONFIG_SYSTEM`. `--git none` is the way out.
- Negative / trade-offs: a git profile's signing key signs nothing by itself.
- Negative / trade-offs: a global setting in the Workspace wins over the git profile, accepted by
  the maintainer. An image whose `~/.gitconfig` sets `user.name` commits under that name.
- Negative / trade-offs: the host's configuration may name programs and files of the host. A
  missing include is skipped. A missing helper for a host but GitHub prints an error at each use.
- Negative / trade-offs: the user's name and address reach each Workspace, a Git URL's included,
  by default.
- Negative / trade-offs: the keys `git.default` and `git.profiles` and the volume's name are a
  public interface, which a later version keeps or moves.
- Follow-ups: the removal of the code for containers from before, once none is left.
- Follow-ups: an agent for signing; helpers for GitHub Enterprise; a phase that names a git too old.

## Enforcement

Tests cite this ADR with a `Verifies:` marker, a whole test module or a test by itself. They lie in
`crates/brood-core/src/git_config.rs`, `crates/brood-core/src/home.rs`,
`crates/brood-core/src/labels.rs`, `crates/brood-core/src/own_volume.rs`,
`crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/removal.rs`,
`crates/brood-core/src/settings.rs`, `crates/brood-core/src/workspace.rs`,
`crates/brood-api/tests/api.rs`, `crates/brood-api/tests/page/mod.rs`,
`crates/brood-cli/tests/claude.rs`, and `crates/brood-cli/tests/settings.rs`. Among them:

- the choice and who makes it (clause 2):
  `each_source_gets_the_hosts_git_configuration_and_a_container_keeps_its_own`,
  `each_source_gets_the_git_profile_chosen_by_the_call_else_by_git_default`, and
  `the_field_git_chooses_the_git_configuration_of_a_start`;
- the git profiles and the settings apart from GitHub (clauses 3, 4, and 15):
  `a_key_of_git_names_no_login_and_no_wrong_git_profile`,
  `git_profiles_are_set_whole_no_file_follows_and_one_in_use_stays`,
  `a_change_of_another_key_leaves_the_git_profiles_of_a_faulty_file_alone`,
  `git_profiles_are_set_whole_and_one_in_use_is_kept`, and
  `git_profiles_are_patched_whole_and_one_in_use_is_answered_with_409`;
- the volume, its label, and its write (clauses 5, 6, 7, and 8): the module of
  `crates/brood-core/src/git_config.rs`,
  `a_volume_of_gits_name_without_the_label_is_refused_before_the_engine_unless_none`,
  `a_failed_write_of_the_volume_fails_the_start_by_the_volume_and_the_cause`, and
  `a_new_container_and_its_rebuild_call_the_engine_in_one_order_per_source`;
- the mount at the system level, SELinux, and the conflicts (clauses 9 and 10):
  `a_workspace_without_host_binds_keeps_selinux`,
  `a_definition_that_sets_gits_system_level_is_refused_before_the_engine_unless_none`, and
  `up_refuses_a_choice_of_git_or_a_definition_that_sets_its_system_level_before_the_engine`;
- the engine tests in `crates/brood-cli/tests/claude.rs` (clauses 8, 9, 11, 12, 14, and 16):
  `git_reads_the_hosts_configuration_read_only_at_the_system_level_and_asks_gh_alone`,
  `a_git_profile_gives_its_identity_over_the_hosts_and_a_change_reaches_the_next_start`, and
  `a_user_of_another_uid_reads_gits_volume_which_none_writes_and_brood_rm_removes`;
- what a container keeps (clause 12):
  `reconcile_returns_what_an_existing_container_keeps_per_source`,
  `a_start_names_each_kept_choice_it_asks_and_the_container_lacks`, and
  `an_unreadable_label_is_refused_with_brood_rm_unless_a_rebuild_chooses`;
- the rebuild (clauses 2, 12, and 13): `the_git_configuration_carries_over_and_an_option_wins`,
  `a_rebuild_without_options_keeps_each_choice_of_the_old_container`,
  `a_git_profile_carries_over_and_one_that_is_gone_is_made_anew_only_by_a_choice`, and
  `a_rebuild_writes_the_volume_once_the_old_container_is_gone_and_none_removes_it`;
- the removal (clause 14):
  `the_removal_removes_the_labelled_volume_after_the_container_and_keeps_another`, the modules of
  `crates/brood-core/src/removal.rs` and `crates/brood-core/src/own_volume.rs`, and
  `a_removal_removes_the_labelled_volume_of_git_without_asking_and_keeps_another`;
- the containers from before (clause 17):
  `a_container_from_before_the_volume_starts_with_its_copy_and_a_rebuild_moves_it`, and
  `a_git_profiles_folder_passes_as_broods_own_only_where_bound_at_its_target`;
- the web UI (clause 18):
  `the_start_form_offers_each_choice_of_git_and_names_one_only_where_the_user_chose`,
  `the_section_of_git_adds_changes_and_removes_git_profiles_and_chooses_the_default`, and
  `a_start_again_names_the_old_containers_choice_and_a_rebuild_names_none`.
