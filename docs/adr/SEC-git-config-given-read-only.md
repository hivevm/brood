# SEC-git-config-given-read-only: Each new Workspace gets a git configuration, chosen at its start among the host's and git profiles, mounted read-only, with `gh` as git's credential helper for GitHub

- **Status:** ⚪ superseded by [SEC-git-config-in-a-volume](SEC-git-config-in-a-volume.md)
- **Date:** 2026-12-22
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the folder `brood/git` in the host user's configuration, the keys `git.*` of `brood/settings.json`, every command that creates a Workspace

## Context

Brood gives a Workspace no git configuration today. The code mounts no `~/.gitconfig` and sets no
variable of git; `git grep -i gitconfig crates` finds nothing. Two things follow in every Workspace
whose image brings no configuration of its own:

- A commit has no `user.name` and no `user.email`. git refuses it, or guesses an identity from the
  container's user and host name.
- `git push` over HTTPS does not find the token of `gh`, although Brood mounts the host's
  `hosts.yml` of `gh` alone in `/brood/gh`
  ([SEC-logins-given-from-host §3](SEC-logins-given-from-host.md)). The
  user passes `-c credential.helper='!gh auth git-credential'` each time, or runs
  `gh auth setup-git`, which writes the helper into a file of the container.

The maintainer asked on 2026-12-22 that git's configuration reach each Workspace, read-only, from
the host or from a git profile chosen at the start. The settings of git and of GitHub stay strictly
apart: GitHub's settings only say whether `gh`'s login is mounted. The sibling ADR
[SEC-logins-given-from-host](SEC-logins-given-from-host.md) decides that. The sibling
[SEC-home-mounted-by-named-folders](SEC-home-mounted-by-named-folders.md) refuses a
Definition's mount of the host's git configuration like any mount of the home. Brood brings that
configuration itself, as this ADR decides.

Forces:

- **Identity is the user's, and it differs by repository.** Work and private repositories commit
  under different names and addresses. Nothing in Brood keeps identities apart.
- **A writable git configuration runs code on the host.** `core.fsmonitor`, `core.pager`,
  `credential.helper`, an alias with `!`, and `core.hooksPath` each name a program that git runs. A
  Workspace that could write the host's `~/.gitconfig` would choose what the host's next `git`
  runs. The specification trusts a Workspace with nothing beyond itself (*Threats & Forbidden
  Actions*).
- **The host's file names the host's programs.** A host's `credential.helper` may be `osxkeychain`,
  `manager`, or `!/usr/bin/gh auth git-credential`. Inside a Workspace the program is missing or
  lies elsewhere. `core.excludesFile` and `include.path` may name files of the host's home.
- **A file bind goes stale.** `git config --global` writes by a lock file and a rename. A bind of
  the single file `~/.gitconfig` keeps the old inode until the container starts again. A bind of a
  folder sees the new file.
- **The host's folder of git holds a secret beside the configuration.** `git credential-store`
  keeps tokens in plain text in `$XDG_CONFIG_HOME/git/credentials` and `~/.git-credentials`
  ([git-credential-store(1)](https://git-scm.com/docs/git-credential-store)). A bind of the folder
  `~/.config/git` would give that file to each process of the Workspace.
- **git reads its system and global configuration from places a variable can name.** Since git
  2.32, `GIT_CONFIG_SYSTEM` takes the place of `/etc/gitconfig`. `GIT_CONFIG_GLOBAL` takes the place
  of both `~/.gitconfig` and `$XDG_CONFIG_HOME/git/config`. A missing file of an `include.path` is
  skipped without an error.
- **The global file is written in a Workspace.** Many Definitions run
  `git config --global --add safe.directory <folder>` in a lifecycle command. A read-only global
  file makes that command fail, and the start with it. The system level lies below the global one,
  and git writes it only for `git config --system`.
- **A configuration can come through the environment.** `GIT_CONFIG_COUNT` with
  `GIT_CONFIG_KEY_<n>` and `GIT_CONFIG_VALUE_<n>`, since git 2.31, adds pairs that win over every
  file and lose to `git -c` ([git-config(1)](https://git-scm.com/docs/git-config)).
- **Credential helpers accumulate.** Each `credential.helper` that matches a URL is added to a list.
  An empty value resets the list ([gitcredentials(7)](https://git-scm.com/docs/gitcredentials)).
  `gh auth setup-git` writes exactly that pair for `https://github.com` and
  `https://gist.github.com`: an empty helper, then `!<path of gh> auth git-credential`.
- **A mount cannot change later.** The engine sets the mounts of a container when it creates it.
  The logins keep their choice on a label for a start again and a rebuild
  ([SEC-logins-given-from-host §5](SEC-logins-given-from-host.md)).

The maintainer decided on 2026-12-22:

- A git profile holds a name, an address, and optionally a signing key, entered in a form of the
  settings. Brood writes the git configuration of the profile itself.
- Other settings of git come from the host's configuration, which the profile's file includes.
- Without a choice, a Workspace gets the host user's own configuration.
- The choice is made at the start, for a local folder and a Git URL alike.
- Brood mounts the configuration read-only, and a Workspace never writes the host's.
- Where `gh`'s login is mounted, git uses `gh` as its credential helper for GitHub.
- Brood sets `gpg.format` beside `user.signingKey`. Without it, `git commit -S` with an SSH key
  looks for GPG. Signing stays off unless the user turns it on.

No criterion of [`docs/SPECIFICATION.md`](../SPECIFICATION.md) names git's configuration yet. G-34
names the logins of Claude Code and `gh`, and G-37 the settings. G-3 and G-4 start a Workspace from
a local folder and a Git URL.

## Decision

We will give each new Workspace a git configuration chosen at its start, the host's or a git
profile's. Brood mounts it read-only and sets git's credential helper for GitHub through the
environment.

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
5. **The host's copy.** Before each start of a container whose choice is not `none`, Brood must
   write the folder `brood/git/host` anew. It lies under `$XDG_CONFIG_HOME`, else under `~/.config`.
   - It holds a copy of each file of clause 1 that exists on the host: `config`, `gitconfig`,
     `ignore`, and `attributes`.
   - It holds a file `system` that Brood writes.
   - `system` first includes `/etc/gitconfig`, the image's own system file, which git skips where
     it is missing.
   - Then `system` sets `core.excludesFile` and `core.attributesFile` to the copies, where they
     exist.
   - Then `system` includes `/brood/git/host/config`, then `/brood/git/host/gitconfig`.
   - Brood must remove the copy of a file that the host no longer has.
6. **A git profile's file.** Brood must write `brood/git/<name>/config` beside the host's copy.
   - It writes the file where the git profile changes, and before each start that chooses it.
   - The file first includes `/brood/git/host/system`.
   - Then it sets `user.name` and `user.email` from the git profile.
   - With an OpenPGP key, it sets `user.signingKey` to the key, and `gpg.format` to `openpgp`.
   - With an SSH key, it sets `user.signingKey` to `key::<key>`, and `gpg.format` to `ssh`.
     git reads a key without `key::` as a path, unless it begins with `ssh-`.
   - Brood must not set `commit.gpgSign` or `tag.gpgSign`. The user signs with `-S`, or by a
     configuration of their own.
   - Brood must remove the folder with the git profile.
7. **Written safely.** Brood must write each file of clauses 5 and 6 by a rename.
   - Each folder has the mode `0700`, and each file the mode `0600`.
   - Brood must not print, log, or send through the API the content of a copy.
8. **Mounted read-only at the system level.** Brood must add read-only bind mounts for the choice,
   and set the variable `GIT_CONFIG_SYSTEM` in the container:
   - For `host`, it binds `brood/git/host` at `/brood/git/host`. `GIT_CONFIG_SYSTEM` names
     `/brood/git/host/system`.
   - For a git profile, it also binds `brood/git/<name>` at `/brood/git/profile`.
     `GIT_CONFIG_SYSTEM` names `/brood/git/profile/config`.
   - For `none`, it adds no mount and sets no `GIT_CONFIG_SYSTEM`.
   - Brood must not set `GIT_CONFIG_GLOBAL`. The global file stays the container's own, in the
     remote user's home, and `git config --global` writes it there.
   - So a global or a repository's setting in the Workspace wins over the host's and the git
     profile's.
   - These are Brood's own mounts. No permission of the host's access is asked for them.
   - `brood/git` lies in the folder `brood`, which
     [SEC-logins-given-from-host §4](SEC-logins-given-from-host.md) counts as a login folder. These
     mounts pass only as Brood's own, by
     [SEC-home-mounted-by-named-folders §4](SEC-home-mounted-by-named-folders.md).
9. **Conflicts.** `brood up` must refuse before any call to the engine, naming the cause and
   `--git none`:
   - where the Definition's `containerEnv` or `remoteEnv` sets `GIT_CONFIG_SYSTEM` or
     `GIT_CONFIG_NOSYSTEM`;
   - where a mount of the Definition lies at `/brood/git`, in it, or around it.

   Neither refusal holds for the choice `none`.
10. **GitHub's helper.** Where the Workspace gets `gh`'s login, Brood must set git's credential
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
11. **Kept.** The label `brood.git` on the container must name the choice it was created with.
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
    - A changed git profile reaches each running Workspace that mounts it, as its folder is bound.
12. **Removed.** Brood must refuse to remove a git profile that `git.default` names. It must refuse
    to remove one that a container's label names too, running or not.
13. **Never written by a Workspace.** No mount of this ADR may be writable.
    - Brood must not write the host's own files of clause 1.
    - Brood must not mount the folder `brood/git` whole, nor a git profile that the choice does not
      name.
14. **In the web UI.** The settings must offer a form for each git profile: name, address, and
    signing key.
    - The settings must offer the choice of `git.default`.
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
- a container that exists, which keeps its mounts and gets no git configuration until a rebuild.

## Latitude

None.

## Alternatives considered

- **Nothing, the status quo** — no mount and no rule. A commit lacks an identity, and a push over
  HTTPS asks for a password, though `gh`'s login lies in the Workspace.
- **Bind the host's configuration as it is** — live, and no copy. The single file `~/.gitconfig`
  goes stale at the host's next `git config --global`. The folder `~/.config/git` carries
  `credentials` along. The two binds also need two variables or a home of known place.
- **Bind the host's files writable** — `git config --global` works in a Workspace. A Workspace then
  chooses what the host's next `git` runs, through `core.fsmonitor` or a helper.
- **A git profile as a whole file the user edits** — any setting of git per profile. The user writes
  git's syntax, the settings cannot check it, and the maintainer chose a form.
- **A git profile that stands alone, without the host's** — no host path leaks in. The aliases,
  ignore rules, and settings of the host would be missing in each Workspace of a git profile.
- **Git's configuration only for a Git URL the user trusts** — no identity reaches code nobody read.
  The maintainer chose the same rule for both: a name and an address are no secret.
- **Git profiles as folders that a command of their own makes, as the login profiles were** — no
  new key in the settings. The maintainer wants git profiles in the settings, in one file under one
  lock.
- **`GIT_CONFIG_GLOBAL` in place of `GIT_CONFIG_SYSTEM`** — the git profile wins over an image's
  own `~/.gitconfig`. But the global file is read-only then, and each
  `git config --global --add safe.directory` of a lifecycle command fails its start.
- **The system file without the image's `/etc/gitconfig`** — one include fewer. A setting the image
  makes for all its users, such as a filter of Git LFS, would vanish.
- **A bind at the container's `~/.gitconfig` or `~/.config/git/config`** — works with every git. The
  remote user's home differs by image, an image's own file collides, and a single file goes stale.
- **The helper written into the git profile's file, or `gh auth setup-git` in the container** — no
  variables. A file holds the helper also where `gh`'s login is withheld. `gh auth setup-git`
  writes into the global file, so the helper would outlive a login withheld at a rebuild.
- **No reset before the helper** — the host's helpers stay. Each push to GitHub runs a host's
  `osxkeychain` or `manager` first, which fails in a Workspace.
- **A copy for each Workspace** — each keeps the host's configuration of its creation. A change on
  the host then reaches no running Workspace, and the copies pile up.

## Sources / Prior art

- git-config(1), *ENVIRONMENT*: `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, and `GIT_CONFIG_COUNT`
  with its pairs win over every file and lose to `git -c` — <https://git-scm.com/docs/git-config>,
  and the manual of git 2.56.1, read on 2026-12-22.
- git-config(1), `user.signingKey`: with `gpg.format = ssh`, a public key stands as `key::<key>`;
  git reads a raw key as a key only where it begins with `ssh-`, a deprecated form —
  <https://git-scm.com/docs/git-config#Documentation/git-config.txt-usersigningKey>, and the manual
  of git 2.56.1, read on 2026-12-22.
- gitcredentials(7): an empty `credential.helper` resets the list of helpers —
  <https://git-scm.com/docs/gitcredentials>, read on 2026-12-22.
- git-credential-store(1): the plain-text files `~/.git-credentials` and
  `$XDG_CONFIG_HOME/git/credentials` — <https://git-scm.com/docs/git-credential-store>.
- git's release notes 2.31.0 and 2.32.0: the pairs of the environment, and `GIT_CONFIG_GLOBAL` —
  <https://github.com/git/git/blob/master/Documentation/RelNotes/2.31.0.adoc> and
  <https://github.com/git/git/blob/master/Documentation/RelNotes/2.32.0.adoc>, read on 2026-12-22.
- GitHub CLI, `gh auth setup-git`: run on 2026-12-22 with `gh` 2.108.0 against a test login, it
  wrote an empty helper and then `!/usr/local/bin/gh auth git-credential` for `https://github.com`
  and `https://gist.github.com` — <https://cli.github.com/manual/gh_auth_setup-git>.
- A trial with git 2.56.1 on 2026-12-22: with the four pairs of clause 10 in the environment, a
  global `credential.helper = osxkeychain` and a host's helper of `gh` ran no more for
  `github.com`. For `example.com`, `osxkeychain` still ran. With `GIT_CONFIG_GLOBAL` set, git read
  no `~/.config/git/config`, and skipped an `include.path` of a missing file.
- A trial with git 2.56.1 on 2026-12-22: with `GIT_CONFIG_SYSTEM` naming a read-only file that
  includes a missing `/etc/gitconfig`, git read the file's `user.name` at the system level.
  `git config --global user.name` then wrote `~/.gitconfig` and won. `git config --system` failed.
- Visual Studio Code Dev Containers copy the host's `~/.gitconfig` into the container at its start —
  <https://code.visualstudio.com/remote/advancedcontainers/sharing-git-credentials>.
- [SEC-logins-given-from-host](SEC-logins-given-from-host.md), whose choice, default,
  label, and rebuild this ADR mirrors.

## Consequences

- Positive: a commit in a Workspace carries the chosen name and address.
- Positive: `git push` over HTTPS to GitHub uses `gh`'s login without an option, where it is given.
- Positive: work and private identities stay apart, like the logins.
- Positive: no Workspace can change the host's git configuration, and so none chooses what the
  host's `git` runs.
- Positive: `git credential-store`'s tokens on the host stay out of every Workspace.
- Positive: `git config --global` works in a Workspace, so a lifecycle command that adds
  `safe.directory` still starts. It writes the container's own home, and reaches neither the host
  nor a git profile.
- Negative / trade-offs: a global setting in the Workspace wins over the git profile, accepted by
  the maintainer. An image whose `~/.gitconfig` sets `user.name` commits under that name.
- Negative / trade-offs: `git config --system` fails in a Workspace with a configuration, as its
  file lies read-only. `--git none` is the way out.
- Negative / trade-offs: git older than 2.32 ignores `GIT_CONFIG_SYSTEM`, and older than 2.31 the
  pairs. Such an image gets neither, and no phase says so.
- Negative / trade-offs: the host's configuration may name programs and files of the host. A
  missing include is skipped. A missing helper for a host but GitHub prints an error at each use.
- Negative / trade-offs: a token in the host's configuration reaches each Workspace, a Git URL's
  included, by default. So does the user's name and address.
- Negative / trade-offs: a git profile's signing key signs nothing by itself. A commit with `-S`
  fails until the Workspace reaches the private key or an agent, which no ADR gives.
- Negative / trade-offs: a change of the host's configuration reaches running Workspaces only at
  the next start of any Workspace, when Brood writes the copy anew.
- Negative / trade-offs: Brood reads the host's configuration and keeps a second copy on the host.
- Negative / trade-offs: the keys `git.default` and `git.profiles` are a public interface, which a
  later version keeps or moves.
- Negative / trade-offs: the glossary's *Profile* goes with
  [SEC-logins-given-from-host](SEC-logins-given-from-host.md), and a *git profile* needs an entry of
  its own.
- Follow-ups: a criterion of the specification for git's configuration of a Workspace, which only
  the human writes; the glossary's entry for a git profile.
- Follow-ups: an agent for signing; helpers for GitHub Enterprise; a phase that names a git too old.

## Enforcement

Tests decide the rules. Each cites this ADR with a `Verifies:` marker once it is written:

- in `crates/brood-core/`, a new Workspace without a choice gets `host`, from a local folder and
  from a Git URL;
- `--git`, the API's `git`, and `git.default` choose in that order, and a name of no git profile is
  refused;
- a rebuild keeps the label's choice, and an option wins;
- the copy holds each file of clause 1 that exists, never `credentials`, and drops one removed;
- the file `system` includes `/etc/gitconfig`, then the copies in git's order, and names the copies
  of `ignore` and `attributes`;
- a git profile's file includes `system`, sets the identity and the signing key, and no
  `gpgSign`, and `gpg.format` by the kind of key;
- a run of git in a container decides that a git profile's name wins over the host's;
- each mount is read-only, at the target of clause 8, with `GIT_CONFIG_SYSTEM` set and no
  `GIT_CONFIG_GLOBAL`;
- a run of git in a container decides that `git config --global` writes, and that its value wins;
- `none` adds no mount and no variable of git;
- the Definition's `GIT_CONFIG_SYSTEM`, its `GIT_CONFIG_NOSYSTEM`, and a mount at `/brood/git` are
  refused before any call to the engine;
- the four pairs of clause 10 stand in the container's environment with `gh`'s login, and none
  without it;
- a run of `git credential fill` for `github.com` calls `gh` alone, with a host's helper in the
  copy;
- a label `brood.git` that is no choice is refused by name, and another choice names `not-applied`;
- a label that names a git profile that is gone refuses a start, and a rebuild without a choice;
- that refusal names `--git`, and a rebuild with a choice passes;
- each folder of clauses 5 and 6 has the mode `0700` and each file `0600`, and a reader sees the old
  file or the new one whole;
- a running container sees a changed git profile without a new start;
- no mount of this ADR is writable, and the folder `brood/git` is never mounted whole;
- a git profile that the choice does not name is not mounted;
- a write into `/brood/git` from the Workspace fails, and the host's own files stay as they were;
- a git profile that `git.default` or a container names is not removed;
- in `crates/brood-core/src/settings.rs`, the keys of git and of the logins refuse each other's
  values, and a private key is refused;
- in `crates/brood-api/tests/page/mod.rs`, the settings show git apart from GitHub, and the start
  form sends no choice that the user did not make;
- in the same file, the form of a git profile offers name, address, and signing key, and saves
  them to `git.profiles`;
- the settings offer the choice of `git.default`, and the start form offers the choice of git for
  a local folder and a Git URL;
- a start again in the web UI names the old container's choice.
