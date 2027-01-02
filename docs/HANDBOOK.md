# Brood Handbook

How to install Brood and work with it: many Dev Containers side by side, one per piece of work,
with coding agents in each. This handbook is for the users of Brood. Whoever changes Brood itself
follows [`AGENTS.md`](../AGENTS.md) and [`CONTRIBUTING.md`](../CONTRIBUTING.md); this handbook
holds no rule of the project. Its links to ADRs give the reasons behind a behaviour; you can
follow the handbook without reading them.

- [1. What Brood does](#1-what-brood-does)
- [2. Installation](#2-installation)
- [3. The first Workspace](#3-the-first-workspace)
- [4. Agentic work](#4-agentic-work)
- [5. Git URLs and the host's logins](#5-git-urls-and-the-hosts-logins)
- [6. What Brood reads of devcontainer.json](#6-what-brood-reads-of-devcontainerjson)
- [7. Forwarded ports](#7-forwarded-ports)
- [8. What a Workspace uses](#8-what-a-workspace-uses)
- [9. The web UI and the local API](#9-the-web-ui-and-the-local-api)
- [10. When `brood up` refuses](#10-when-brood-up-refuses)
- [11. Upgrading](#11-upgrading)
- [12. Commands at a glance](#12-commands-at-a-glance)

## 1. What Brood does

A **Workspace** is a Dev Container that Brood started from a `devcontainer.json`: of a folder on
the host, or of a Git URL that Brood clones. Brood reads `devcontainer.json` itself and needs no
Node.js and no `devcontainer` CLI. Into each container it places a small **Brood Server**. It talks
to it through the standard streams of `docker exec`, so the container opens no port and never
reaches the host's container engine. Terminals, commands, files, and Claude Code run over that
tunnel. Each terminal or command is a **Session** that runs on when `brood` ends.

Brood is one static binary, `brood`, with a CLI and a web UI. The words this handbook uses are
those of the [glossary](GLOSSARY.md).

## 2. Installation

### Requirements

- A Linux host on x86_64. The release ships no binary for macOS or Windows yet.
- A container engine with a Docker-compatible API: Docker, Podman, or Kiri. Rootless engines work.
- Containers on x86_64 or aarch64. Each image needs nothing of Brood's.
- Network access for pulling images, Features, Claude Code, and `gh`.
- `curl` on the host, in a folder of `PATH` outside the home, so that Claude Code and `gh` are
  loaded once for all Workspaces. Brood takes none from `~/bin` or `~/.local/bin`, where a
  Workspace could plant one. Without it, each Workspace loads its own Claude Code, and gets no
  `gh`.

Each pull request tests `brood` on a Linux host on x86_64, against containers on x86_64. The
tests run on Docker, rootful and rootless Podman, and Kiri. That is what the specification's
portability goal, Q-4, measures. The release builds the Brood Server for aarch64 containers too,
but no test measures it yet.

### Download and check a release

A release on [GitHub](https://github.com/hivevm/brood/releases) holds one archive for x86_64
Linux: `brood`, linked static, with the Brood Server for x86_64 and aarch64 containers embedded in
it.
Check it against `SHA256SUMS` and its build provenance, then unpack it. A release from 0.3.0 on
is built from its tag `version/<version>`; 0.2.0 and 0.1.0 were built from `refs/heads/main`:

```console
$ sha256sum -c SHA256SUMS
$ gh attestation verify brood-<version>-x86_64-unknown-linux-musl.tar.gz --repo hivevm/brood \
    --signer-workflow hivevm/brood/.github/workflows/release.yml --source-ref refs/tags/version/<version>
$ tar -xzf brood-<version>-x86_64-unknown-linux-musl.tar.gz
```

`brood` carries its Brood Servers embedded, so the file alone places them, wherever it lies. Keep
the unpacked folder, and link `brood` into your `PATH`:

```console
$ mkdir -p ~/.local/share ~/.local/bin
$ mv brood-<version> ~/.local/share/brood
$ ln -sf ~/.local/share/brood/brood ~/.local/bin/brood
$ brood --version
```

`brood` takes a Brood Server from the first of these that holds it:

1. the folder `BROOD_SERVER_DIR` names, as a build from source needs: see *Build, Test & Run* in
   the [README](../README.md#build-test--run);
2. the Brood Servers embedded in `brood`;
3. the folder `brood-server/` beside `brood`, even through a symbolic link, where a build from
   source keeps them.

### Ready the engine

`brood` reaches the engine through `DOCKER_HOST`, or through `/var/run/docker.sock` where that
variable is not set.

- **Docker, rootful:** the default socket works for a user in the group `docker`.
- **Docker, rootless:** `export DOCKER_HOST=unix://$XDG_RUNTIME_DIR/docker.sock`.
- **Podman, rootless:** enable the user's API socket once, and name it:

  ```console
  $ systemctl --user enable --now podman.socket
  $ export DOCKER_HOST=unix://$XDG_RUNTIME_DIR/podman/podman.sock
  ```

- **Podman, rootful:** `sudo systemctl enable --now podman.socket`, and
  `DOCKER_HOST=unix:///run/podman/podman.sock` for a user allowed to use it.
- **Kiri:** its package `kiri-lite` serves the API on `/run/kiri/docker.sock` for the group
  `kiri`. Give your user access, start the engine, and log in again, since a group joined counts
  only for later logins:

  ```console
  $ sudo kiri host-access "$USER"
  $ sudo systemctl start kiri
  $ export DOCKER_HOST=unix:///run/kiri/docker.sock
  ```

Put the `export` in your shell's profile. Then check that `brood` reaches the engine:

```console
$ brood ls
  NAME   STATE       SOURCE
```

An empty list is right on a new host; an error names what failed. `brood ping <container>`
goes one step further with any running container: it places the Brood Server and prints what its
Handshake reports. The server keeps running in the container after `brood` ends, behind a Unix
socket under `/run/brood/` that only its user enters. It opens no network port.

## 3. The first Workspace

### From a folder

```console
$ brood up ~/src/hello
brood: pulling mcr.microsoft.com/devcontainers/base:debian
brood: creating
brood: starting
brood: placing
brood: loading-claude
brood: installing-claude
workspace: hello
source:    /home/me/src/hello
container: 3f2a9c81d0e4 (created)
folder:    /workspaces/hello
user:      vscode
server:    brood-server <version>
claude:    installed
brood: brood daemon (pid 4711) holds the forwards; `brood daemon status` lists them
```

`brood up` reads `.devcontainer/devcontainer.json`, or `.devcontainer.json`, of the folder. It
reports each step on standard error as it begins: cloning, pulling or building the image,
installing Features, creating and starting the container, running lifecycle commands, placing
the Brood Server, and installing Claude Code. The Workspace is named after the folder and lies at
`/workspaces/<name>`, its folder bound from the host. A second `brood up` of the same folder
starts its stopped container again, or finds it running.

A Workspace's name starts with a letter or a digit, holds letters, digits, `.`, `_`, and `-`, has
at most 63 characters, and is unique: two folders of the same name cannot both be Workspaces. A
Git URL's Workspace is named after its repository, by the same rule.

### From a Git URL

```console
$ brood up https://github.com/team/hello.git
```

Brood clones the repository with a short-lived helper container, so the host needs no git. The
clone lies in the volume `dc-projects`, at `dc-projects/<repo>`, and the Workspace sees its own
clone alone. `--into ~/src` clones into `~/src/<repo>` on the host instead. Where something else
lies there already, Brood refuses to clone and leaves it as it is. A folder that does not answer
within 10 seconds, such as one on a network mount that hangs, fails the start, which names it; so
does a local folder that `brood up` starts. Brood runs at most 16 reads of folders at once, each
until it answers, also after it was given up; while 16 have not answered, a further start of a
folder fails at once and says so. A clone
made before is reused as it is, without a fetch. Private repositories, branches, and removing a
clone are not supported yet. A Git URL is code nobody on your host may have read, so Brood gives
it less: see [chapter 5](#5-git-urls-and-the-hosts-logins).

### Find and choose Workspaces

```console
$ brood ls
  NAME   STATE       SOURCE
  hello  running     /home/me/src/hello
$ brood use hello
current workspace: hello (running)
```

Every command that acts in a Workspace's container takes a Workspace's name as an optional
argument: `brood ping`, `brood restart-server`, `brood shell`, `brood exec`, `brood claude`,
`brood sessions`, `brood attach`, `brood kill`, `brood forward`, and `brood stats`, and
`brood task` and `brood launch` with `--container`. So `brood shell hello` opens a terminal in
`hello`. Where no Workspace has that name, the argument names a container by its name or id, such
as the short id `brood up` prints. A Workspace's name wins over a container's name.

Given none, these commands act on the current Workspace, and fail with a message that names
`brood use` where there is none; `brood stats` shows every running Workspace instead. `brood up`
does not make a Workspace current; `brood use <name>` does.

### Stop a Workspace

`brood stop <name>` stops the Workspace's container with all it runs, its Brood Server and its
Sessions included. The container stays with its files, and `brood up` starts it again. Where
Sessions run, `brood stop` lists them and asks on a terminal, and refuses elsewhere; `--force`
stops it all the same. It refuses too where it cannot list them: in a paused Workspace, or where the
Brood Server is not reached or does not answer within 10 seconds. In the web UI, *Stop* in the menu
beside the Workspace's name asks in each of these cases.

*Start* there brings a stopped one back. It gives no permission: where a Git URL's definition has an
`initializeCommand`, the Workspace reaches ports of the host, or its start command reads a variable
of the host, the start is refused and asks, as `brood up` without `--allow-host-command`,
`--allow-host-ports`, or `--allow-host-env` does. The web UI offers the variables with a checkbox,
and it shows the command with a button that runs it. It shows the addresses a container exposes on
with a button that allows them, as `--allow-exposure` does. It shows the ports of the host the
Workspace reaches with a button that allows them all, as `--allow-host-ports` does. Each holds for
that start alone. The container stays until then.

### Rebuild a Workspace

A change of the `devcontainer.json`, its Dockerfile, or its Features reaches a Workspace only in a
new container. `brood rebuild <name>` replaces it, as *Rebuild…* does in the menu beside the
Workspace's name in the web UI. The clone or folder and the volumes stay. Its Sessions end, and what
you installed in the container by hand goes. Where Sessions run, `brood rebuild` asks and refuses as
`brood stop` does; `--force` rebuilds it all the same. A local folder that does not answer within
10 seconds, such as one on a network mount that hangs, fails the rebuild, which names it, as it
fails a start.

- **A mistake costs no container.** Brood reads the definition, builds the image, and lets the
  engine create a container like the new one on trial. Where one of these fails, such as at a mount
  of a host folder that is missing, the old container runs on as it was. After that, only the start
  of the new one can still fail, or the engine itself. Then put it right and run `brood up`, or
  *Start again* in the web UI. A clone made by `--into` that has no container left then starts as
  your own local folder, so read its definition first.
- **Conversations.** They lie in the Workspace's own [folder of Claude Code's
  data](#claude-codes-data-in-a-workspace), or without Claude Code's login in its volume
  `brood-claude-<name>`. A rebuild keeps both and mounts the one the new container's logins ask
  for, so a rebuild that gives or withholds Claude Code's login does not show the other one's
  conversations.
- **Logins and display carry over.** An option such as `--logins` or `--display` wins; `brood
  rebuild` takes those of `brood up` but `--into`. What a Git URL may do on this host is asked for
  again, such as `--allow-host-command` or `--allow-host-path`. The web UI offers the paths and the
  variables, and shows the `initializeCommand` with a button that runs this one on the host.
- **Each Workspace from before is rebuilt once.** A container that mounts a folder of the home
  other than the Workspace folder and Brood's own mounts, such as one made by hand, or one whose
  older Brood mounted `gh`'s whole folder or Claude Code's whole folder, starts no more. `brood up`
  names each such mount and `brood rebuild <name>`. The rebuild makes it anew, with `gh`'s
  `hosts.yml` alone and Claude Code's data in a new, empty folder of its own, and is refused while
  its definition still has such a mount; drop it there, or move its folder out of the home. The
  conversations from before stay in the host's Claude Code folder, where `claude` on the host still
  finds them; Brood copies nothing of them.
- **A container of an older Brood** does not say whether its folder came from a Git URL. Its first
  rebuild treats a folder with a git remote as if it did, and asks for what it reaches of the host.
  It carries over no display of a Git URL either, so name `--display` again. `brood rm` and `brood
  up <folder>` make it a local folder's again.
- **Newer packages.** An image is used again while its Dockerfile and its files stay the same.
  `--no-cache`, or the checkbox in the web UI, pulls the base image again, and builds and installs
  everything anew. This needs the disk space of both images.
- **The clone stays as it is.** Brood fetches nothing into it. Where it lies in `dc-projects` and
  the definition has a `build`, the running container is paused while Brood reads the files for it.
  The running container of a clone made by `--into` is paused too, while Brood replaces it. Where
  the engine cannot pause one, `brood stop` the Workspace first. A rebuild you interrupt can leave
  the container paused. Then run `brood rebuild <name> --force`, since Brood can list no Session of
  a paused container.

### Remove a Workspace

`brood rm <name>` removes the Workspace's container with all it runs. Its clone in `dc-projects`,
or its host folder, stays, so that `brood up` brings it back. Where Sessions run, `brood rm` lists
them and asks on a terminal, and refuses elsewhere; `--force` removes it all the same. It refuses
too where it cannot list them, as `brood stop` does. A Workspace that was current is no longer.
Its volume of [git's configuration](#git-in-a-workspace), `brood-git-<name>`, goes after the
container, without a question: it holds only what Brood wrote. `brood rm` says so; where the engine
refuses, it names `docker volume rm brood-git-<name>` and goes on.

Its [folder of Claude Code's data](#claude-codes-data-in-a-workspace), with its conversations and
auto memory, stays unless you say otherwise. On a terminal, `brood rm` asks whether to remove it
too, and keeps it on an empty answer; `--claude-data keep` and `--claude-data remove` answer without
asking, and elsewhere it stays. The web UI's dialog *Remove* asks the same, with keeping checked.
The folder goes only after the container, and a symbolic link in it is removed, never followed.
A Workspace without Claude Code's login keeps its data in the volume `brood-claude-<name>`, which
counts as part of its folder: it is kept, listed, and removed with it. It carries its source as a
label, and a new Workspace of another source refuses it as it refuses such a folder. A volume whose
folder is gone, as where `claude.dataFolder` moved, is listed by its label and removed by its name.

```console
$ brood claude-data ls
NAME                     SIZE       WORKSPACE                SOURCE
hello                    12.4 MiB   hello                    /home/me/src/hello
old-api                  3.1 MiB    -                        https://github.com/me/old-api.git
$ brood claude-data rm old-api
```

`brood claude-data ls` lists each folder with its size, its volume's included, its Workspace, and
the source its record names; a folder kept from a removed Workspace has none.
`brood claude-data rm <name>` removes one whose Workspace is gone, with its record, and refuses
one in use: `brood rm <name> --claude-data remove` removes both. A new Workspace of the same name
and source takes a kept folder up.

## 4. Agentic work

### Claude Code in a Workspace

`brood up` installs Claude Code where the Workspace's user lacks it, and over one older than the
host's copy. Once the copy answers in its place, it says both versions, as
`brood: claude-brought-up Claude Code 2.1.0 → 2.1.352`. A newer one stays. One whose version Brood
cannot read, or compare with no copy at hand, stays too, and the phase `claude-kept` says why; so it
does where another Claude Code stands first on `PATH` after the install. The host keeps one copy of
Anthropic's release `stable` in `~/.cache/brood/claude`, or under `$XDG_CACHE_HOME`, about 300 MB.
Each install asks Anthropic first which version is current, and the host's `curl` loads it only
where the copy is older. Without network, the copy serves as it is, and `brood up` says so. The
folder can be deleted at any time.

Where the host has no `curl`, or the copy does not serve, Anthropic's own installer runs in the
Workspace. It needs `bash` and `curl` or `wget` in the image. Where the image lacks them, `brood up`
names the reason and starts the Workspace all the same. `--no-claude` skips the install, and
`brood settings start.claude false` skips it for each start.

```console
$ brood use hello
$ brood claude                       # interactive, in a terminal
$ brood claude -p "Fix the failing test in src/parse.rs"   # headless
$ brood claude -p "Summarise the open TODOs" -- --model sonnet
```

`brood claude` starts Claude Code in the Workspace's folder, through the user's login shell, from
its `PATH` or from `~/.local/bin`, where the installer puts it. With `-p` it runs headless, prints
the result, and ends with Claude Code's exit status, so a script can run it. Arguments after `--`
go to Claude Code.

A local folder's Workspace shares your host's login of Claude Code and `gh`: log in once on the
host with `claude login` and `gh auth login`, and every such Workspace uses it. Chapter 5 says
what a Git URL's Workspace gets.

#### Claude Code's data in a Workspace

A Workspace with the host's login of Claude Code shares the host's folder of Claude Code,
`~/.claude` or the one `CLAUDE_CONFIG_DIR` names, as its base. A renewal of the login anywhere holds
everywhere, and the prompt history `history.jsonl` and `.claude.json` are shared too. Over that
base, each Workspace keeps the data of its own use in a folder of its own, and reads your settings
read-only ([OPS-claude-data-kept-per-workspace](adr/OPS-claude-data-kept-per-workspace.md)):

- **Its own.** The conversations and auto memory in `projects/`, `sessions/`, `file-history/`,
  `todos/`, `plans/`, the caches, `plugins/`, and the rest of the places of each use lie in
  `<data folder>/<name>`, after the Workspace's name. The data folder is
  `~/.local/share/brood/claude`, or under `$XDG_DATA_HOME`; `brood settings claude.dataFolder
  <folder>` moves it for the next new container. It may not be the home, hold it, or meet the
  folders of Claude Code, of `gh`, or Brood's own folders of configuration, cache, and state.
- **Read-only.** `settings.json`, `CLAUDE.md`, `keybindings.json`, `skills/`, `agents/`,
  `commands/`, a hook or status line script, and every other entry at the top of the host's folder.
  Change them on the host; each Workspace sees the change. `brood up` creates the ones the
  recognised list names where the host lacks them, and names in the phase `claude-data-shared`
  each entry it does not know.
- **Plugins.** The plugins installed on the host reach each Workspace read-only at
  `/brood/claude-plugins`, by `CLAUDE_CODE_PLUGIN_SEED_DIR`. A definition may not mount there, nor
  set that variable.

A Workspace without the login gets the volume `brood-claude-<name>` as its whole folder of Claude
Code, and nothing of the host's: Claude Code asks for a sign-in there, and keeps it there. It binds
no host path for Claude Code, so a Git URL's Workspace in a volume keeps SELinux unless another
bind turns it off; its remote user owns the volume. The
Workspace's folder then holds nothing it uses.

Under a rootful engine, such as Docker as `root`, a new Workspace whose remote user is root gets
no login of Claude Code, even where you ask for it: root would write the host's folder as the
host's root. It keeps its data in the volume, and the phase `claude-login-withheld` says so. Name
a `remoteUser` other than root in the `devcontainer.json`, as `"remoteUser": "vscode"`, then run
`brood rebuild <name> --logins host`: a rebuild without `--logins` keeps the logins the container
has. Brood decides before it pulls the image, so a definition that names no user counts
as root.

A file `<name>.brood-source` beside the folder names the source it belongs to. A new Workspace of
the same name and source takes up a folder that is there, and the phase `claude-data-kept` says so.
One of another source is refused until `brood claude-data rm <name>` removes the folder. A
symbolic link at the top of the host's folder refuses the start: put the file or folder itself
there.

### `gh` in a Workspace

`brood up` installs `gh` too, unless the Workspace's login shell finds one
([OPS-programs-current-from-host-copies](adr/OPS-programs-current-from-host-copies.md)).
It does so whether or not the Workspace gets the login of `gh`. `--no-gh` skips it, and
`brood settings start.gh false` skips it for each start:

- The host's `curl` loads the latest release once, about 15 MB, into `~/.cache/brood/gh`, or under
  `$XDG_CACHE_HOME`. Brood puts it at `/usr/local/bin/gh` before the create commands run.
- Without network, the copy serves as it is. Where there is none, the phase `gh-missing` names the
  reason, and the Workspace starts all the same.

**Its login and its configuration.** A Workspace with the host's login of `gh` gets the host's
`hosts.yml` alone. `gh` writes that file in place, so a sign-in, a renewal, a switch of accounts, or
a logout in one Workspace or on the host reaches every other
([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)). Its folder in the
Workspace belongs to the Workspace's user, and the first `gh auth login` there writes a `config.yml`
of its own. So aliases and `gh config` live in each Workspace's own `config.yml`, and the host's
stays as it is.

**In place of a Feature.** Where a definition names the Feature
`ghcr.io/devcontainers/features/github-cli` and Brood brings `gh`, Brood leaves that Feature out. So
it does with `ghcr.io/anthropics/devcontainer-features/claude-code`, where it installs Claude Code.
The phase `features-replaced` names each with its options, such as a pinned version, which then
does not hold. The web UI shows it as a warning. Brood keeps the Feature where another one needs it,
and where the host has no copy to place.

### git in a Workspace

Each new Workspace gets your git configuration, read-only
([SEC-git-config-in-a-volume](adr/SEC-git-config-in-a-volume.md)):

```console
$ brood up ~/src/hello
$ brood up ~/src/hello --git none
```

- With `--git host`, the default unless `git.default` names another, Brood copies what git reads
  as global on the host: `~/.config/git/config`, `~/.gitconfig`, `ignore`, and `attributes`. It
  never reads `credentials` or `~/.git-credentials`. The copy lies in the Workspace's own volume
  `brood-git-<name>`, which Brood writes anew through the engine before each start of a stopped
  Workspace, and mounts read-only at `/brood/git`. The Workspace reads it at
  `/brood/git/host/system` at git's system level.
- Each user of the container reads the volume, whatever its UID: each folder has the mode `0755`
  and each file `0644`. So a token in your configuration, such as in a URL of
  `url.<base>.insteadOf`, reaches each of them.
- A change of your configuration or of a git profile reaches a Workspace at its next start. One
  that runs keeps what it started with.
- `git config --global` in the Workspace writes the Workspace's own file, which wins over the
  host's. Nothing a Workspace does reaches your files.
- `--git none` gives git nothing of the host. A definition that sets `GIT_CONFIG_SYSTEM` or
  `GIT_CONFIG_NOSYSTEM`, or mounts at `/brood/git`, starts only with `--git none`.
- Where the Workspace gets `gh`'s login, `gh` is git's only credential helper for
  `https://github.com` and `https://gist.github.com`, whichever `--git` you chose. A helper of your
  own, such as the keychain's, never runs there for GitHub. A definition that sets
  `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_*`, or `GIT_CONFIG_VALUE_*` starts only without `gh`'s
  login.
- A container keeps the choice it was created with, which its label `brood.git` names.
  `brood rebuild <name>` keeps it too, and `brood rebuild <name> --git <choice>` changes it. A
  rebuild to `--git none` removes the volume.
- The volume is no host path, so a Workspace without other host binds keeps SELinux with it.
- `brood rm` and the web UI's removal remove the volume after the container, without asking. A
  volume of that name without the label `brood.source` is none of Brood's: a new Workspace of that
  name starts only with `--git none` until you remove or rename it, and a removal leaves it.
- A container made by a Brood before the volume binds a copy in `~/.config/brood/git` instead,
  which Brood writes anew before each of its starts, for your user alone; a change of its git
  profile reaches it at once. Under SELinux it runs with `label=disable`. `brood rebuild <name>`
  moves it to the volume.

A git profile gives a Workspace another identity than your host's, such as the one of your work,
on top of your configuration. You set them as a whole, in JSON:

```console
$ brood settings git.profiles '{"work": {"name": "Me", "email": "me@work.example", "signingKey": "ssh-ed25519 AAAA…"}}'
$ brood up ~/src/hello --git work
$ brood settings git.default work
```

- A git profile's name has 1 to 32 characters out of `a-z`, `0-9`, and `-`, begins with a letter,
  and is neither `host` nor `none`, nor a login's name. `name` and `email` are needed.
  `signingKey` takes an SSH public key, or an OpenPGP key ID or fingerprint, never a private key.
- Brood writes the git profile's file, `/brood/git/profile/config`, into the volume of a
  Workspace that chose it, before each start, from the settings as they are then. It includes your
  configuration first, then sets `user.name`, `user.email`, and the signing key with
  `gpg.format`. It never turns signing on: `git commit -S` or `commit.gpgSign` in the Workspace
  does.
- The volume holds the file of that git profile alone. A Workspace that runs keeps the identity it
  started with; `brood stop` and `brood up` give it a change.
- `--git` wins over `git.default`. A git profile that `git.default` or a container names, running
  or not, is not removed; `brood rm` the container or rebuild it with another `--git` first. A
  container whose git profile is gone starts no more: `brood rebuild <name> --git <choice>` makes
  it anew.

### Sessions run on

Each terminal and each command is a Session in the container, and runs on when `brood` ends.
`brood shell` opens the login shell of the container's user in the Workspace's folder, on a
terminal that follows the size of yours:

```console
$ brood shell
… Ctrl-P Ctrl-Q
detached from Session 1; `brood attach 1` attaches to it again
$ brood sessions
  ID  KIND      STATE       ATTACHED  WATCHERS  STARTED  COMMAND
   1  terminal  running     no               0       4m  (login shell)
$ brood attach 1
```

- **Detach** from a terminal with Ctrl-P Ctrl-Q, or by closing it. `--detach-keys`, or the
  variable `BROOD_DETACH_KEYS`, sets other keys in `docker`'s form, such as `ctrl-x,x`.
- **Attach again** with `brood attach <id>`: the last 1 MiB of what the Session printed comes
  first, and a terminal's screen is redrawn. A second attach takes the Session over; the first is
  told so.
- **Watch** with `brood attach --watch <id>`, without typing into it. Any number may watch.
- **End** a Session with `brood kill <id>`, with SIGTERM unless `--signal <name>` names another. An
  interactive shell ignores SIGTERM; `--signal HUP` ends it.
- A lost connection is opened again for up to 30 seconds, with the output that came meanwhile.

`brood exec [<name>] -- <command>` runs a command without a terminal, as a Session too. Its
output goes to `brood`'s standard output and error, `brood`'s input to its input, and `brood` ends
with its exit status:

```console
$ brood exec -- sh -c 'echo out; echo err >&2; exit 3'
out
err
$ echo $?
3
```

Ctrl-C reaches the command as `SIGINT`, and `brood` ends with the command's status. Another
signal, such as `SIGTERM` or `SIGHUP`, detaches `brood` and ends it with 128 and the signal's
number; a lost connection or a takeover ends it with 1. The command runs on, and
`brood attach <id>` prints later what it printed meanwhile. A `brood` that did not see its Session
end never ends with 0, except on a detach on purpose from a terminal.

### Several agents side by side

One Workspace per piece of work keeps the agents apart: each has its own container, its own
folder, and its own Sessions. Name each container by the id `brood up` prints:

```console
$ fix=$(brood up ~/src/app-fix-login | awk '/^container:/ {print $2}')
$ report=$(brood up ~/src/app-new-report | awk '/^container:/ {print $2}')
$ brood claude "$fix" -p "Fix the login timeout; run the tests" &
$ brood claude "$report" -p "Add the monthly report; run the tests" &
$ wait
$ brood sessions "$report"
```

A headless run detached by a lost connection keeps running in its Session; `brood attach <id>`
prints what it printed meanwhile and ends with its status. A NUC project, for example, works each
ticket in a clone and a Workspace of its own.

### VS Code's tasks and launch configurations

A project's `.vscode/tasks.json` and `.vscode/launch.json` run in its Workspace without VS Code,
and without a debugger:

```console
$ brood task
ui:dev  (background)
ui:build
$ brood launch
Tauri dev  [lldb]
Example: metric tree  [node-terminal]
$ brood launch "Example: metric tree"
brood: opening http://localhost:5173
```

- `brood task <label>` runs the task after those it depends on, one after another, attached as
  `brood exec` runs a command. A `shell` task's line runs in your shell, as `SHELL` names it. A
  task with `isBackground` runs on as a Session once a line matches its `background.endsPattern`,
  such as Vite's `ready in … ms`; after 2 minutes without it, the run goes on. A background task
  that runs already is reused.
- `brood launch <name>` runs the `preLaunchTask` first. Then `lldb` with `cargo` builds and runs
  the executable the build reports, and `lldb` with `program` runs that program. `node-terminal`
  runs its `command`, and `chrome` opens its `url` on the host. A Java configuration, or another
  type that needs a debugger, runs its `preLaunchTask` alone.
- `serverReadyAction` with `openExternally` or `debugWithChrome` opens its address in the host's
  browser at the first line its `pattern` matches; only an `http` or `https` address opens. A
  compound starts each configuration as a Session, and `brood launch` and the tab Run wait for
  their addresses.
- `shell`, `process`, `cargo`, and `npm` tasks run; a label `cargo: build` runs `cargo build` where
  no task is labelled so. A task of another type, such as `gradle`, needs its extension of VS Code;
  brood lists it and names it where it would run. `${workspaceFolder}`,
  `${workspaceFolderBasename}`, `${env:NAME}`, and `${input:id}` are read; an input is asked on the
  terminal. Any other variable is refused by name.
- The web UI lists both on the left of the tab Run, each with *Start*, *Restart*, and *Stop*, and
  shows the output of the one chosen beside them. *Stop* sends SIGTERM, and offers SIGKILL where the
  program runs on. While a compound still starts, it sends SIGTERM to what started so far, as does a
  reload of the page; what ignores it runs on in the column of Sessions. A background task that a
  configuration started first runs on, and has a *Stop* of its own
  ([API-vscode-runs-with-guessed-uri](adr/API-vscode-runs-with-guessed-uri.md)).

### Settings

`brood settings` lists what you would otherwise repeat at each call, with each value and where it
comes from. `brood settings <key> <value>` sets one, and `brood settings --unset <key>` takes it
back:

```console
$ brood settings start.claude false
KEY                          VALUE          FROM
logins.claude                on             built-in
logins.gh                    auto           built-in
logins.trusted               {}             built-in
git.default                  host           built-in
git.profiles                 {}             built-in
start.claude                 false          file
start.gh                     true           built-in
start.cloneInto              -              built-in
telemetry.otlp               -              built-in
telemetry.protocol           http/protobuf  built-in
telemetry.metrics            true           built-in
telemetry.logs               true           built-in
telemetry.traces             true           built-in
telemetry.metricInterval     60000          built-in
claude.telemetry             true           built-in
claude.telemetryTraces       true           built-in
claude.telemetryLogInterval  5000           built-in
claude.telemetryRepository   true           built-in
claude.dataFolder            -              built-in
```

| Setting | What it does | The option that wins |
|---|---|---|
| `logins.claude` | whether a local folder's Workspace gets Claude Code's [login](#logins): `on` at first, or `off` | `--logins` |
| `logins.gh` | whether a local folder's Workspace gets `gh`'s login: `auto` at first, by a GitHub remote of its repository; `on`; or `off` | `--logins` |
| `logins.trusted` | the [trusted sources](#trusted-sources), whose Git URLs get a login; none at first | `--logins` |
| `git.default` | the [git configuration](#git-in-a-workspace) of a new Workspace: `host` at first, `none`, or a git profile's name | `--git` |
| `git.profiles` | the [git profiles](#git-in-a-workspace), each with its `name`, `email`, and optional `signingKey`; none at first | `--git` |
| `start.claude` | whether a start installs Claude Code; `true` at first | `--claude`, `--no-claude` |
| `start.gh` | whether a start installs `gh`; `true` at first | `--gh`, `--no-gh` |
| `start.cloneInto` | the host folder a Git URL is cloned into; the volume at first | `--into`, and `--into ''` for the volume |
| `telemetry.otlp` | the collector `brood serve` and the Workspaces send to; none at first | `--otlp`, and `OTEL_EXPORTER_OTLP_ENDPOINT` |
| `telemetry.protocol`, `.metrics`, `.logs`, `.traces`, `.metricInterval` | how and what [`brood serve`](#telemetry-to-a-collector) and the [software in the Workspaces](#telemetry-of-the-workspaces-own-software) send | the [variable of each](#telemetry-to-a-collector) in `containerEnv`, for that container alone |
| `claude.telemetry`, `.telemetryTraces`, `.telemetryLogInterval`, `.telemetryRepository` | what Claude Code in the Workspaces sends | the variable of each in `containerEnv`, for that container alone |
| `claude.dataFolder` | the host folder that holds [each Workspace's data of Claude Code](#claude-codes-data-in-a-workspace); `brood/claude` under `~/.local/share`, or under `$XDG_DATA_HOME`, at first | none |

They hold for `brood` and for the web UI alike, whose dialog *Settings* changes them too. A start
reads them anew, and a `brood serve` that runs takes up a change of `telemetry.*` within 10
seconds. They are in `~/.config/brood/settings.json`, or under `$XDG_CONFIG_HOME`
([API-settings-file-with-program-keys](adr/API-settings-file-with-program-keys.md)). A Git URL whose
clone is in the volume already stays there, whatever `start.cloneInto` says. But for
`logins.trusted`, no setting stands in for an option that lets a repository at your host, such as
`--allow-host-command`.

## 5. Git URLs and the host's logins

A repository started by its URL may be code nobody on your host has read. Brood therefore keeps
the host's access from it unless you ask
([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md),
[SEC-lifecycle-and-host-commands](adr/SEC-lifecycle-and-host-commands.md),
[SEC-url-sources-read-within-clone](adr/SEC-url-sources-read-within-clone.md)).

| | Local folder | Git URL |
|---|---|---|
| Logins of Claude Code and `gh` | what `logins.claude` and `logins.gh` say: Claude Code's, and `gh`'s where the repository has a GitHub remote | none without `--logins` or a [trusted source](#trusted-sources) |
| `initializeCommand` on the host | runs | only with `--allow-host-command` |
| A mount of the login folder of Claude Code or `gh` itself | left out, and named; the login you chose lies in its place | left out, and named |
| A mount of the home or of a folder that holds it, such as `source=${localEnv:HOME}`, `~/.ssh`, or `~/.gitconfig`, but for the Workspace folder and what lies in it | refused, whatever the logins | refused, also with `--allow-host-path` |
| Another mount that reaches a login, such as one in the folder `CLAUDE_CONFIG_DIR` names | refused | refused |
| `${localEnv:GH_TOKEN}` and other login variables | read with the host's logins | refused without `--logins host` |
| Any other mount of a host path outside the clone and the home, such as `source=/srv/data` | allowed | only with `--allow-host-path`, see [below](#paths-and-variables-of-the-host) |
| `${localEnv:...}` of any other variable | read | only with `--allow-host-env`, see [below](#paths-and-variables-of-the-host) |
| A mount of a folder `brood` of your configuration, cache, data, or state, or of one around it | refused | refused |
| Ports of the host's loopback that `customizations.brood.hostPorts` names | reached | only with `--allow-host-ports`, else refused with the ports named; the web UI asks with a button |
| An `appPort` that names an address of the host, such as `"0.0.0.0:4320:4320"` | exposed there | only with `--allow-exposure`, else on `127.0.0.1` |
| The host's display that `customizations.brood.display` asks for | given | only with `--display` |
| Files read outside the clone, or through a symbolic link | read | refused |
| A mount of an engine's socket that exists on the host | left out, and named as not applied | left out, and named as not applied |
| A mount of the volume `dc-projects`, with the clones of other repositories | allowed | refused |
| A mount that reaches another clone on the host, the folder around its own, or the one `start.cloneInto` names | allowed | refused, whatever the logins |
| A mount of a folder that holds the engine's socket, such as `/run`, or a `workspaceMount` that reaches it | refused | refused |

- **The host's logins.** With the choice `host`, Brood mounts the host's folder of Claude Code: the
  one `CLAUDE_CONFIG_DIR` names, else `~/.claude`. Of `gh` it mounts the file `hosts.yml` alone,
  writable, from the folder `GH_CONFIG_DIR` names, else `$XDG_CONFIG_HOME/gh` or `~/.config/gh`.
  They lie at the place the definition's `containerEnv` gives in `CLAUDE_CONFIG_DIR` and
  `GH_CONFIG_DIR`, else where the definition mounts the host's folder, else at `/brood/claude` and
  `/brood/gh`. A missing host folder is created, and a missing `hosts.yml` too, empty, for you
  alone. Every agent in such a Workspace can read these credentials.
- **Each program by itself.** `--logins host:gh` gives the login of `gh` and withholds that of
  Claude Code, and `host:claude` the other way round. `host:claude,host:gh` is the same as `host`.
- **In the web UI.** The dialog *Settings* has a section for each program, *Claude Code* and
  *GitHub*. Each says whether a local folder's new Workspace gets the login. *Start a
  Workspace* asks for no login: it says which ones the new Workspace gets, and leads to the
  settings. Its switches *GitHub CLI (gh)* and *Claude Code* only decide what Brood installs.
- **The definition's own mounts are replaced.** A definition may mount a login folder itself, as a
  NUC project does with `~/.claude`. Brood leaves that mount out, and any other at a login's place.
  The phase `logins-replaced` names each, with what lies there now, and the web UI shows it as a
  warning. The `devcontainer.json` stays as it is.
- **Refused with a login.** A `remoteEnv` that sets `CLAUDE_CONFIG_DIR` or `GH_CONFIG_DIR`, since
  Brood's processes would look elsewhere; and two places that coincide or nest.
- **Not shown.** The web UI shows no file that holds a login, whatever link leads to it.
- **No logins.** `brood up` names it in the phase `logins-withheld`. Log in inside the
  Workspace where needed; that login stays in its container and is lost with it.
- **Read the definition first.** `--logins host` and `--allow-host-command` trust the repository
  with your host: its agents use your accounts, and its host command runs as you.
- A Workspace keeps the mounts it was created with. To change them,
  [rebuild it](#rebuild-a-workspace).
- A clone made by `--into` stays a Git URL's while it has the container of one. That holds also
  where *Start* in the web UI or `brood up <folder>` starts it by its folder. Once `brood rm`
  removed that container, `brood up <folder>` starts it as your own local folder, whose definition
  may run commands on your host. Read it first: whoever worked in the Workspace can have changed it.
- A container made before 0.7.0, or by `brood up <folder>`, does not say that its clone is a Git
  URL's, so a start by folder takes the clone for your own local folder. Replace it once: `brood rm
  <name>`, then `brood up <url> --into <parent folder>`, which for the clone `~/src/hello` is
  `--into ~/src`. Name `--logins` and `--display` again where you want them. Where that start is
  refused, do not start the folder instead.
- To give such a clone a new container, [rebuild it](#rebuild-a-workspace): it then stays a Git
  URL's. A start that finds its `origin` changed is refused until you set it back.

### Paths and variables of the host

The definition of a Git URL may ask for a folder of your host, such as a package cache or `~/.ssh`,
or for the value of a variable. Brood refuses to start it and names all it asks for, with the
options that allow each
([SEC-host-access-asked-each-start](adr/SEC-host-access-asked-each-start.md)):

```console
$ brood up https://github.com/team/hello.git --allow-host-path ~/.cache/npm --allow-host-env EDITOR
```

- An option allows one path, and none below or above it, or one variable by its name. Each may be
  given several times. The path that counts is the one a symbolic link leads to.
- Nothing is remembered, also not for a [trusted source](#trusted-sources): the definition of a
  clone can change until the next new container.
- A container that exists keeps its mounts and its environment, and starts without the options. Its
  commands are read from the definition as it is now: a variable in the start command, or in the
  create commands where they did not finish, needs `--allow-host-env` at that start too.
- A mount whose path Brood cannot follow to its end is refused: a link that leads nowhere, or a
  folder you may not read yourself.
- A path allows no login, no engine's socket, and no other clone, which have rules of their own.
- A path in your home, or one that holds it, is refused for every source and every choice of
  logins, and no option allows it
  ([SEC-home-via-workspace-and-logins](adr/SEC-home-via-workspace-and-logins.md)). Only the
  Workspace folder and what lies in it pass, beside the logins Brood mounts itself. The refusal
  names the definition, the mount, and why: in the home, holds the home, no absolute path, or no
  `HOME`. Drop the mount, or move its folder out of the home. A Workspace folder that is the home
  or holds it, such as `brood up ~`, or that meets a folder `brood` of yours or the folder of a
  login, such as `~/.claude`, is refused too.
- In the web UI, the refused start lists each path and variable with a checkbox, none of them
  checked. *Start with what is checked* tries again with those.
- A variable that stands only in the source of a mount needs no option of its own, since the path
  shows its value. A mount of what lies in the clone needs none either.

### Logins

A Workspace gets the host's login of Claude Code and of `gh`, or none, each program apart
([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)):

```console
$ brood up ~/src/hello --logins host:claude
$ brood up https://github.com/team/hello.git --logins none
```

- `--logins host` gives both, `--logins none` neither, and `--logins host:claude` or
  `--logins host:gh` that program's alone. `--share-logins` is the same as `--logins host`, and is
  refused beside another choice of `--logins`. Where a start is refused because the definition
  reaches a login, the web UI leads to the settings.
- `brood settings logins.claude off` and `brood settings logins.gh off` keep a login from each
  local folder that names no choice, and `on` gives it. The web UI's *Settings* do so with a switch
  for Claude Code and a choice of three for GitHub. A Git URL gets a login only where you name it
  at its start or trust its source.
- `logins.gh` is `auto` at first: a local folder's Workspace gets `gh`'s login where its
  repository has a remote on `github.com`, in `url` or `pushurl`, as `.git/config` states it.
  Brood reads that file and runs no git, hook, or program. `brood up` names the remote in the phase
  `logins-by-remote`, or that it found none.
- Sign in on the host, or inside a Workspace with the host's login, with `claude` and
  `gh auth login`; each Workspace with that login has it then. Where the host holds no login of a
  program a Workspace gets, `brood up` says so in the phase `logins-missing`.
- A definition's own mount of `~/.claude` or of gh's folder gives way to the host's login. Any
  other mount that reaches a login is refused.
- Brood keeps no profiles of logins. A choice that names one is refused. Brood does not read the
  profiles of an older Brood in `~/.config/brood/logins`; delete them when you like. A container
  whose label names a profile is refused at its start; `brood rebuild <name> --logins <choice>`
  makes it anew, or `brood rm <name>` removes it. A settings file whose trusted entry names a
  profile is refused, naming the key: set it to a choice of `host` or `none`. An older Brood's
  `logins.default` is a key Brood does not know: it names it and reads the two keys above. Delete
  it from the file when you like.

### Trusted sources

A trusted source gives each new Workspace from its Git URLs a login without `--logins`
([SEC-logins-host-or-none-chosen](adr/SEC-logins-host-or-none-chosen.md)):

```console
$ brood logins trust 'github.com/hivevm/*' host
$ brood logins trust github.com/hivevm/playground none
$ brood up https://github.com/hivevm/nectar.git
```

- A source is one repository, `<host>/<path>`. With `/*` at its end it is each repository directly
  below a path. Quote the `*` for your shell. The source that names the repository itself wins, so
  `none` leaves one out.
- It gives the host's logins with `host`, none with `none`, or one program's alone with
  `host:claude` or `host:gh`. The start names the trusted source in the phase
  `logins-trusted`. `--logins` wins over it.
- **Whom you trust.** Whoever can write to such a repository, or make one under that owner, can use
  the login. Only the logins are trusted: the host command, the host's ports, and the display still
  take their options.
- A URL matches with `https://`, with `ssh://`, or as `git@<host>:<path>`. One with a port matches
  no source. Neither does one whose path differs in upper and lower case, or whose user or password
  holds a character other than a letter, a digit, `.`, `_`, `~`, or `-`.
- Brood gives the login only to a clone it made and recorded in `~/.config/brood/clones.json`. A
  clone that an older `brood` made, or that was moved, has no record: the phase `logins-withheld`
  says so. Name `--logins` at its start, start a clone on the host by its folder, or move the clone
  away and let Brood clone it anew.
- Where a clone's `origin` was changed to another repository since, Brood refuses to start it. So
  it does where you took a password with other characters than those above out of the URL. A change
  from `https` to `ssh` at the same host and path is none.
- The record keeps the folder of a clone you deleted. Where you use that folder for something else,
  take its entry out of `clones.json`, or no Git URL's Workspace can mount it.
- `brood settings` lists the sources, and `brood logins untrust <source>` removes one. A container
  that exists keeps its logins. The web UI's *Settings*, *Git sources*, does the same.

## 6. What Brood reads of devcontainer.json

Brood interprets a subset of the
[Dev Container specification](https://containers.dev/implementors/json_reference/). It refuses a
definition with any other property by name, before it calls the engine
([API-definition-subset-grown-by-adrs](adr/API-definition-subset-grown-by-adrs.md)).

| Property | What Brood does |
|---|---|
| `name` | read; the Workspace is named after the folder or the repository |
| `image` | pulled where the engine lacks it |
| `build` | built from its Dockerfile, see below |
| `workspaceFolder` | the folder in the container, `/workspaces/<name>` by default |
| `workspaceMount` | the mount of the source, a bind of the folder by default |
| `remoteUser`, `containerUser` | the user of the processes Brood starts, and of the container |
| `containerEnv` | the container's environment |
| `remoteEnv` | the environment of the processes Brood starts; `${containerEnv:NAME}` reads the container's |
| `mounts` | binds, volumes, and tmpfs, as strings or objects; a relabel option, and a mount of the engine's socket, is named and not applied, see below |
| `features` | Features from an OCI registry, installed into a derived image |
| `overrideFeatureInstallOrder` | the order of Features that could install together |
| `initializeCommand` | runs on the host before the container; for a Git URL only on request |
| `onCreateCommand`, `postCreateCommand` | run once in a new container, as the Workspace's user |
| `postStartCommand` | runs at each start |
| `forwardPorts`, `portsAttributes`, `otherPortsAttributes` | ports forwarded to the host, see [chapter 7](#7-forwarded-ports) |
| `appPort` | forwarded as `forwardPorts`; `"8080:80"` serves port 80 at the host's 8080, and `"0.0.0.0:8080:80"` on that address of the host |
| `runArgs` | eight flags of `docker run`; `--security-opt` is named and not applied, see below |
| `hostRequirements` | `cpus` and `memory` checked against the engine; `storage` and `gpu` named as not acted on |
| `shutdownAction` | accepted, named as not acted on |
| `customizations` | `brood` read: `hostPorts`, see [chapter 7](#7-forwarded-ports), and `display`, see below; the other tools' ignored |
| `$schema` | ignored |

Variables: `${localWorkspaceFolder}`, `${localWorkspaceFolderBasename}`,
`${containerWorkspaceFolder}`, and `${localEnv:NAME}` with an optional default after a colon.
`${containerEnv:NAME}` stands only in `remoteEnv`
([API-container-env-in-remote-env](adr/API-container-env-in-remote-env.md)). Not supported yet:
Docker Compose, `postAttachCommand`, and every property not in the table.

**`build`.** A definition with `build` in place of `image` builds from `dockerfile`. The folder
`context`, the definition's own by default, goes to the engine, less what a `.dockerignore` at its
root leaves out. A Dockerfile outside the context is sent with it. `args` and `target` reach the
build; any other key of `build` is refused. Brood builds with the classic builder, which every
engine runs, so syntax only BuildKit reads, such as `RUN --mount` or a heredoc, fails. The image is
tagged `brood-build:<hash>` of its inputs, and a later `brood up` with the same inputs builds
nothing
([ARC-images-built-from-dockerfile](adr/ARC-images-built-from-dockerfile.md)).

**`runArgs`.** Eight flags, as `--flag=value` or as two elements; any other but `--security-opt` is
refused by name
([API-run-args-named-or-refused](adr/API-run-args-named-or-refused.md)):

- `--add-host <name>:<address>`, the address an IP address or `host-gateway`;
- `--network host`, which `brood up` names in the phase `host-network`;
- `--pids-limit <n>`;
- `--hostname <name>`;
- `--tmpfs <path>[:<options>]`, the options `mode=<octal>`, `size=<size>`, and one each of `rw` or
  `ro`, `exec` or `noexec`, `suid` or `nosuid`, and `dev` or `nodev`
  ([API-run-args-named-or-refused](adr/API-run-args-named-or-refused.md)). Without them the engine's
  defaults hold, and the engines differ: Docker runs no program from a tmpfs, and Podman does. So
  write `exec` or `noexec` where it matters. A tmpfs in `mounts` takes `tmpfs-mode` and
  `tmpfs-size` alone;
- `--memory <size>`, such as `4g`;
- `--memory-swap <size>`, memory and swap together, with `--memory`; or `-1` for no limit of
  swap;
- `--cpus <n>`, such as `1.5`.

`--security-opt <value>` is read and not applied, and `brood up` names each value in the phase
`not-applied`. Brood sets `label=disable` itself where a container needs it. A value that confines
more, such as `no-new-privileges`, has no effect either
([API-run-args-named-or-refused](adr/API-run-args-named-or-refused.md)).

**`hostRequirements`.** `brood up` compares `cpus` and `memory`, such as `"8gb"`, with what the
engine offers, its virtual machine's on macOS. Where it offers less, the phase `host-requirements`
names it, and the Workspace starts all the same. `storage` and a `gpu` asked for are named as not
acted on.

**Windows on the host's display.** A Tauri application, or any other program with a window,
shows it on the host's screen where the Workspace asks for the display: with `brood up --display`,
the switch of the web UI's start, or in the definition:

```json
"customizations": { "brood": { "display": true } }
```

Brood then gives the new container the host's Wayland socket, and its X11 sockets with a cookie
from `xauth`. It gives `/dev/dri` with its groups too, where the host has a GPU; otherwise WebKit
renders in software. `bun tauri dev` in the Workspace then opens its window on your desktop.

- It takes effect when the container is created. A container made without it starts as it is, and
  `brood up` names how to create it anew; `brood rebuild <name> --display` does so in one step. In
  the web UI, *Show its windows on this host* in the Workspace's menu does it after it asks. The tab
  Run offers the same where a program's output says that it found no display.
- The display is the one of the environment `brood up` or `brood serve` runs in. Where it has none,
  as over SSH, `--display` refuses, and a definition's ask is named and the Workspace starts
  without it. The X11 cookie is written again at each start, and `brood rm` removes it.
- Under rootless Podman, a Git URL's Workspace in a volume runs as another user than yours, and
  the display can refuse it; `brood up` names that.
- Any process in a Workspace with X11 can read the host's screen and every key typed. Give the
  display to the Workspaces that need it. A Git URL's definition asks for it only with
  `--display`.
- Only a Linux host gives its display. A socket path that changes after your next login leaves the
  container's binds stale until it is created anew
  ([SEC-host-display-only-where-asked](adr/SEC-host-display-only-where-asked.md)).

**Features.** `features` names Features such as `ghcr.io/devcontainers/features/github-cli:1`
with their options. Brood installs them and their dependencies in order into an image derived
from `image` or the build, kept for the next Workspace of an equal definition. A
`devcontainer-lock.json` beside the definition pins their digests. A Feature's `capAdd` and
`securityOpt` are named and not applied. A Feature's mount of a host path is refused, a bind or a
volume whose source is an absolute path. Brood leaves out two Features
[whose program it brings itself](#gh-in-a-workspace).

On a Linux host, the Workspace's user takes the host user's UID and GID in the derived image, so
that it writes into the bound folder. That holds for a source bound from a host folder, under a
rootful engine or rootless Podman, where neither user is root. Rootless Podman then runs the
container in the user namespace `keep-id`. Rootless Docker keeps the image's IDs
([ARC-host-ids-for-remote-user](adr/ARC-host-ids-for-remote-user.md)).

Where the engine enforces SELinux, as on Fedora and RHEL, a container reads no host folder
outside its own label. A Workspace whose container binds a host path then runs with the security
option `label=disable`. Such a bind is the folder, a bind in `mounts`, the shared logins, or the
display, and the copy of git's configuration of a container from before its volume. `brood up`
names it in the phase `selinux-off`. SELinux
then does not separate that container from the host; its namespaces, capabilities, and seccomp
still do. Brood relabels no host folder, and a Workspace without host binds keeps SELinux
([SEC-selinux-off-and-no-relabel](adr/SEC-selinux-off-and-no-relabel.md)).

A mount written for Podman may carry `z`, `Z`, `relabel=shared`, or `relabel=private`. Brood reads
the option and does not apply it. `brood up` names it with the mount's target in the phase
`not-applied`, with or without SELinux, and that of a Feature's mount when it creates the container.
`Z` therefore gives the mount no label of its own
([SEC-selinux-off-and-no-relabel](adr/SEC-selinux-off-and-no-relabel.md)).

**The engine's socket.** A definition written for VS Code may mount the socket of Docker or Podman.
Where that socket exists on the host, Brood starts the Workspace without the mount and names it in
the phase `not-applied`. `docker` and `podman` in the Workspace then reach no engine, also where
`containerEnv` sets `DOCKER_HOST`. A mount of a folder that holds the socket, such as `/run`, is
refused, and so is the whole home where the socket lies in it. A `workspaceMount` that reaches the
socket is refused too
([SEC-engine-socket-kept-out](adr/SEC-engine-socket-kept-out.md)).

## 7. Forwarded ports

`brood forward [<name>]` shows a Workspace's ports, served on the host's `127.0.0.1` at the
same port numbers: the `forwardPorts` of its definition, and each port a process in it starts to
listen on, within a second or two.

- A host port that is taken falls back to the next free one, unless `requireLocalPort` is set.
- `portsAttributes` gives a port a `label` and a `protocol`. `onAutoForward: ignore` keeps it
  closed, and `silent` serves it unannounced. `openBrowser` and `openPreview` open
  `http://localhost:<port>` in the host's browser once the port is served, once per port while
  the container runs. The browser is the one `BROWSER` names, else `xdg-open`, or `open` on macOS
  ([API-host-browser-opened-on-request](adr/API-host-browser-opened-on-request.md)).
- `appPort` is forwarded as `forwardPorts` is. A pair `"<host>:<container>"` serves the port in
  the container at that host port, or not at all.
- A triple `"<address>:<host>:<container>"` serves it on that address of the host alone, such as
  `"0.0.0.0:4320:4320"` on every address, where other machines of the network reach it. The
  address is an IPv4 address, or an IPv6 address in brackets, such as `"[::]:8080:80"`; a host
  name is refused. A Git URL's definition exposes only with `brood up --allow-exposure`, and
  without it serves the port on `127.0.0.1`. A container keeps the addresses it was created
  with: a Git URL's one that exposes starts again only with `--allow-exposure`. Brood does not
  open the host's firewall
  ([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)).
- A UDP port a process binds is served as UDP, and so is a port of `forwardPorts` whose
  `protocol` is `udp`. A UDP port in the ephemeral range, 32768 to 60999 by default, is found
  only when `forwardPorts` names it.
- A Workspace on the host's network gets no found port forwarded; its ports are the host's.

### Ports of the host

A test in a Workspace can reach a service on the host, such as a browser's debugging port. Name
the port in the definition, and the brood daemon holds it while the Workspace runs:

```json
"customizations": { "brood": { "hostPorts": [9222] } }
```

Or for one run: `brood forward --host-port 9222`, held until Ctrl-C. Either way `localhost:9222` in
the Workspace reaches `127.0.0.1:9222` of the host, through the tunnel, under every engine. No
`socat` and no bridge address is needed, and a server that checks its `Host` sees `localhost`.
Only the ports named are reached, and only on the host's loopback. A Git URL's `hostPorts` hold
only with `brood up --allow-host-ports`, or by the button *Allow them and start* of the web UI.
Without it, the start of its new container is refused before anything is pulled or created, and
names the ports
([SEC-host-ports-allowed-per-start §4](adr/SEC-host-ports-allowed-per-start.md)). A port taken in
the Workspace is shown with its error.
A port where the container engine answers, such as a Docker that listens on `127.0.0.1:2375`, is
refused and shown with its error, even where the engine starts after the Workspace reached the
port, whoever allowed it
([SEC-host-ports-allowed-per-start §6](adr/SEC-host-ports-allowed-per-start.md)). An engine
that speaks only TLS is not recognised, but it asks for a client certificate the Workspace lacks.
A container keeps the ports it was created with. Where it reaches a port that the definition and
the flags no longer allow, a port dropped from `hostPorts` or a Git URL's port without
`--allow-host-ports`, `brood up` refuses to start it and names the port. `brood rebuild <name>`
creates it anew, for a Git URL whose definition still names host ports only with
`--allow-host-ports`, and for a Git URL `brood up --allow-host-ports` starts it as it is.
The order of `hostPorts` and a port named twice make no difference. A port the definition adds is
named, and the container reaches it once created anew
([SEC-host-ports-allowed-per-start §4](adr/SEC-host-ports-allowed-per-start.md)).

The port of a [collector](#telemetry-of-the-workspaces-own-software) on the host's loopback is held
the same way, for every Workspace, a Git URL's included, and shown beside the others. It is no
`hostPorts`, so no start is refused for it
([OPS-one-collector-shown-per-signal §9](adr/OPS-one-collector-shown-per-signal.md)).

### The daemon

The forwards outlive `brood`. `brood up`, `brood forward`, and `brood serve` start a
`brood daemon` in the background where none runs. It holds the forwards of every running
Workspace until `brood daemon stop` or the host's restart. `brood daemon status` lists them, and
Ctrl-C on `brood forward` leaves them held. Its socket lies in `$XDG_RUNTIME_DIR/brood/`, or in
`/tmp/brood-<uid>/`. Where it cannot start, no port is forwarded, and `brood forward` and
`brood serve` say so
([API-app-ports-one-tab-each](adr/API-app-ports-one-tab-each.md)).

## 8. What a Workspace uses

```console
$ brood stats
  NAME                  CPU    MEMORY                  PIDS
  hello                 12.5%  256.0 MiB / 7.6 GiB        9
brood daemon (pid 4690): 12.0 MiB memory, peak 14.0 MiB, 0.8 s cpu time
$ brood stats 3f2a9c81d0e4
cpu:       12.5%
cpus:      1.50 at most
cpu time:  312.4 s
memory:    256.0 MiB of 4.0 GiB
peak:      1.2 GiB
pids:      9 (peak 40)
net:       1.0 KiB in, 2.0 KiB out
block:     0 B read, 4.0 KiB written
server:    brood-server (pid 214): 8.0 MiB memory, peak 12.0 MiB, 0.4 s cpu time
```

`brood stats` shows what each running Workspace uses now, as the engine counts it: CPU, 100% for
each CPU kept busy, memory without the page cache, and processes. Its last line is the brood
daemon's own use on the host. `brood stats <name>`, or a container, shows one Workspace in full.
That adds the peaks since its container started and its limit of CPUs, which the Brood Server reads
in the container's cgroup. It also adds the Brood Server's own share. A peak stays `-` where the
kernel does not offer it: under cgroup v1, with an older kernel, or in a container that shares the
host's cgroup namespace. Each count waits about a second, while the engine samples twice. The web UI
shows the same, and `brood serve`'s own use beside the daemon's
([API-workspace-usage](adr/API-workspace-usage.md)).

To bound a Workspace, give it limits in `runArgs`: `--memory`, `--memory-swap`, and `--cpus`, as
[chapter 6](#6-what-brood-reads-of-devcontainerjson) lists them. Use the peaks to size them.

## 9. The web UI and the local API

```console
$ brood serve
brood serve: open http://127.0.0.1:41873/?token=3f9c…e21a
```

`brood serve` serves the web UI on `127.0.0.1`. It listens on the port of the last `brood serve`,
where that is free, so that the browser finds the chats and the settings it keeps for that address;
otherwise on one the system picks. `--port` names another, and `--port 0` always lets the system
pick.

The address carries a token that is new at each start and holds until `brood serve` ends. So after a
restart, a page still open from before shows *offline* beside Brood's name: open the address that
the new `brood serve` prints. On the same port, the chats are there again.

### The sidebar and the starts

The sidebar lists every Workspace with its state and its use, kept live. *New*, in the menu at its
foot, starts one from a folder, which a dialog helps to choose, or from a Git URL. The UI starts a
Git URL without a login unless a [trusted source](#trusted-sources) names it, or you turn its
switch, and always without its host command; use `brood up --allow-host-command` for that.
*About*, in the same menu, says in brief what Brood is and names the version of the `brood serve`
that serves the page.

The start form tells which login each program gets, and why. For a local folder, and for a Git URL
that a trusted source matches, it offers a switch for `gh`'s login. Its preset is what a start
without a choice gives: for a local folder, `logins.gh`, whose `auto` follows the GitHub remote of
the folder's repository, which the form names, or it says that it found none; for a Git URL, the
trusted source's entry. Turn the switch, and the start names the whole choice, as `--logins` does;
leave it, or turn it back, and Brood decides. A Git URL that no trusted source matches gets no
switch and no login. A Workspace started again keeps the logins its container has, and so does a
rebuild.

The start form also offers the [git configuration](#git-in-a-workspace), for a local folder and a
Git URL alike: the host's, none, or a git profile. It stands at `git.default`; choose another, and
the start names it, as `--git` does. A Workspace started again names the choice its container has.

Each start stands in the list at once and shows there what it reports, so several may run at the
same time. A start that failed stays until you start it again or dismiss it, and the menu of a
Workspace shows its start again. A reload of the page forgets these reports, while the starts go on.

Below them stand the other containers, the volumes, and the networks of the engine; each group
folds. A container selected there shows its logs, and *Start*, *Stop*, and *Remove*, each of which
asks first. Only a stopped one is removed, and its volumes stay. The engine removes one started with
`--rm` once it stops, its anonymous volumes included, and the UI asks again before that. The volumes
and networks are there to look at and not to change.

The foot shows the used and the free space of the partition that holds the engine's data, and how
many CPUs the engine offers.

### A Workspace in the web UI

For the Workspace selected, the middle opens a terminal, chats with Claude Code, shows its files
read-only, and runs its [tasks](#vs-codes-tasks-and-launch-configurations). The menu beside its name
stops, starts, and removes it.

The column on the right, which the button at the top right shows and hides, holds its state, its
source, its use and peaks, its storage on the disk, its forwarded ports, and its Sessions. A port
served over TCP is a link that opens it in a new tab. Each Session has buttons to open, watch, or
end it. The UI ends a login shell with SIGHUP and any other Session with SIGTERM, and offers SIGKILL
for one that runs on. A stopped Workspace shows this column, the menu, and a *Start*, until it runs
again.

### The shell

*Shell* goes back to the shell the page opened before, where it still runs. Else it goes to the
youngest that runs without a client, such as after a new `brood serve`, and starts one where there
is none. It leaves alone one that another client writes to. *New shell* starts another. The terminal
has the colors of the page, light or dark.

`claude` in a shell runs Claude Code interactively, or `~/.local/bin/claude` where the shell's
`PATH` lacks that folder.

### The chat with Claude Code

The tab Claude is a chat with Claude Code. Enter sends a prompt, and Shift+Enter adds a line. Each
answer shows its Markdown as soon as it is there.

**What it does.** While Claude Code works, the last line of the chat says what it does now and for
how long, such as *Reading notes.txt*, what a command is for, or *Running agent* with what that one
does. Each tool it used stays above as a line: green once it is done, red where it failed, and grey
where nothing is known of its end, as of one that waits for your permission. A command or an agent
in the background is green once it was started. A click opens its input and its result, the first
10,000 characters of each, and the images of the result. Files that Claude Code hands to you stand
in the chat itself, with what it says of them: an image shows, and any other opens beside the chat.
A click on an image shows it as large as it fits.

**What an agent reports.** The report of an agent, and that a command in the background ended, reach
Claude Code as a user's message. The chat shows them as a line, such as *Report of an agent*, that
opens to the text. A prompt you send while Claude Code works stands where Claude Code took it up.

**What it thinks.** While it thinks, that line says *Thinking* with the seconds. After that a line
such as *Thought for 46s* stays, and opens to a summary of the thought where Claude Code gives one;
one too old for that gives none. The time holds the wait for the model too, and a thought of less
than a second without a summary leaves no line. After a reload of the page, the seconds of what runs
may count anew.

One Claude Code stays open for the chat and takes each next prompt, also one sent while it works,
until `/clear` or another conversation ends it. It runs on when the page closes, and a page opened
again goes on with it. The history comes from Claude Code's own record;
[*Conversations*](#conversations) finds the others. Where that record is gone, as with a container
made anew, the chat begins a new conversation with the same model, effort, and mode, and says so
above the prompt.

**Suggestions.** After an answer, Claude Code may suggest the next prompt, grey in the empty field:
Tab or the right arrow takes it, Enter then sends it, and typing dismisses it. Each suggestion
counts toward your usage limit; the section *Claude Code* of *Settings* turns them off.

**Model, effort, and mode.** The line under the prompt, as in Claude Code, sets what Claude Code
runs with. In its menus the arrows move, and a digit chooses. The models are those the Workspace's
Claude Code names once it started, or when the page finds it running again, as after a reload,
with its older ones under *More models*, and the effort offers the levels the chosen model takes. A
new chat offers those of the chat before, marked *From the last chat*, until its own Claude Code
names them. A Claude Code that runs may not name models offered after its start: *Restart Claude
Code* in the menu ends it and starts another on the same conversation, with the chosen model,
effort, mode, and fast mode. It waits while Claude Code works, asks, or runs Remote Control. A
model that lacks the chosen effort sets the effort back to its default; where Claude Code refuses
the model, as while it works, the model and the effort stay as they were. Where the chosen model
takes fast mode, the menu shows a switch *Fast mode*. It is billed at a higher rate, from usage
credits. Claude Code may pause it for a while after a rate limit, and where Claude Code keeps it
off, the switch goes back off and the chat says why. Each answer names the model and the tools
that were denied. The mode says what Claude Code may do, as its
[documentation](https://code.claude.com/docs/en/permission-modes) tells in full:

| Mode | What Claude Code does |
|---|---|
| *Accept edits* | changes files in the Workspace's folder, and runs simple file commands such as `mkdir`, `mv`, and `rm` there, without asking; a new chat has this mode |
| *Plan* | reads and plans, and changes no file |
| *Auto* | does what its own safety check lets pass |
| *Don't ask* | does only what its settings allow beforehand, and reads |
| *Bypass permissions* | does nearly everything, unchecked |
| *Default* | follows Claude Code's own settings; one that is open already goes to the mode that asks |

Shift+Tab in the prompt goes through *Default*, *Accept edits*, *Plan*, and *Auto*; the other two
are only chosen in the menu or by `/mode`. *Bypass permissions* needs a Claude Code started with it:
the next prompt starts one, unless Remote Control is on. Take care with this mode: the container
keeps Claude Code from the rest of your host, but not from the Workspace's bound folder and other
mounts, nor from the [logins](#5-git-urls-and-the-hosts-logins) the Workspace has, such as your
GitHub account.

`/clear` in the mode *Default* goes back to *Accept edits*; in any other, the new chat keeps the
mode. A chat your browser kept from before *Accept edits* became the first mode stays in its own
until then.

**Questions.** In any mode that asks, the chat shows what Claude Code wants to do, with *Allow* and
*Deny*, and a question of its own with its choices. Claude Code waits for your answer, and a badge
*Needs your input* says so. Its own questions show one at a time, each choice with a letter. A
click chooses it, and so does its letter key once the card has the focus, after a click into it or
a Tab, and the up and down arrow keys go between the choices. *Something else* takes an answer of
your own, and Enter in its field goes on to the next question without an answer, or sends them
all where none is left. A single choice moves on to the next question without an answer. The
arrows ‹ › or, in the card, the left and right arrow keys go between several questions, and
*Send all*, or *Send* for one question, sends them once each has an answer. *Decline* answers none.

**Commands.** A `/` lists commands. These act in the page:

| Command | What it does |
|---|---|
| `/model`, `/effort`, `/mode` | set the value named, or open the menu; `/model` also takes a model the menu lacks |
| `/plan` | go to the mode *Plan*, and send the task that follows it; alone in that mode, go back to *Accept edits* |
| `/clear` | start another conversation, and end the Claude Code of this one |
| `/resume` | open the list of [*Conversations*](#conversations) |
| `/remote-control` | start [Remote Control](#remote-control), or end it |

Any other, such as a skill in the Workspace's `.claude`, goes to Claude Code.

**Files for a prompt.** A file pasted, dropped, or added with *+*, such as a screenshot, of at most
20 MiB, goes into `.brood/uploads/` of the Workspace's folder, which git ignores, and the prompt
names it. The chat shows an image among them, and any other file by its name. The files stay there
until you delete them.

### Files beside the chat

A file an answer names, by a link or by a path such as `src/main.rs:12`, opens beside the chat on a
click: Markdown rendered or as its source, any other text with its line numbers. It can be copied
and downloaded. A name without a folder, such as `Cargo.toml`, or without an extension opens only
where it is a link.

Where the remote `origin` of the Workspace's folder is on GitHub, `#12`, `owner/repo#12`, and the
hash of a commit in an answer are links to it, as in rendered Markdown. The folder must be the top
of its repository, and no submodule. Brood does not check that GitHub has what they name, so a color
such as `#333` is a link too. A hash of twelve digits is none, since it is rather a container's id.

Strokes beside rendered Markdown stand for its headings: the colored one shows where you read, and
under the pointer they open to a list that goes to the heading you click. Markdown larger than 256
KiB, or with a line of more than 5,000 characters, shows as its source. A binary file is there only
to download, and so is a text larger than 1 MiB. An image shows. A file larger than 20 MiB does not
open.

### Remote Control

*Remote*, at the left under the prompt, shares the chat with claude.ai and the Claude app: both
sides see the same conversation, and both write into it at any time. It turns green once Claude Code
is connected, and the line above the prompt then links the session on claude.ai. Where it cannot
connect, as without a login of a Claude subscription, that line says why. Another click ends it, and
so does the end of the chat's Claude Code; switched on again, it is a new session on claude.ai. A
question answered on one side goes away on the other.

### Conversations

*Conversations*, under the prompt, lists those Claude Code had in the Workspace's folder, whether in
this chat, a shell, an editor of the same container, or by Remote Control. `/resume` opens the list
too. The one you choose shows its history in the chat, the latest messages first and earlier ones on
a click: what you and Claude Code said, what it thought, and the tools it used, with their input and
result. The page reads it from Claude Code's own record each time and stores none of it.

Under the conversation the chat shows, the list names your prompts in it, the first above. Choose
one to go to its place in the chat. *Show earlier prompts* reads the ones before.

- **One that runs elsewhere,** as in a shell, is followed every three seconds, and takes no prompt
  from the chat, since two that write one conversation lose messages. The line above the prompt
  opens its terminal, where Brood has one, or goes on in a copy.
- **One that another page holds open** is followed too. *Go on here* takes it over.
- **One that ended** takes your next prompt.
- **Where nobody knows,** as with a Claude Code too old for `claude agents --json`, the chat goes on
  in a copy alone. The line above the prompt offers it.
- **A Claude Code that Brood did not start is not seen.** One in a terminal of the Workspace can
  have an ended conversation open, with the host's login or without. The chat says so before your
  first prompt in a conversation you opened, and offers to go on in a copy.

Claude Code removes a conversation after 30 days by default. A new version of it may write its
record in a form the page cannot read; the page then says so, and `claude --resume` in the terminal
shows the history.

### The settings dialog

*Settings*, in the menu at the foot of the sidebar, opens a dialog. It sets the theme, light, dark,
or as the system has it, and the colours, Terracotta, facet's baseline, or one of its presets, the
text size and the cursor of the terminals, and whether the chat suggests the next prompt. Each such
change holds at once, also in a terminal that is open, and stays in this browser alone. The sections
*Claude Code*, *GitHub*, *Git*, *Git sources*, and *Telemetry* change the [settings](#settings) of
the host, which `brood` reads too. Each section offers only its topic's keys, and a change in one
leaves the others' keys as they were:

- *Claude Code* and *GitHub*: whether Brood installs the program, and whether a local folder's new
  Workspace gets the host's [login](#logins). Claude Code's is a switch of `logins.claude`.
  GitHub's is a choice of `logins.gh`: with a GitHub remote, always, or never. Each leaves the
  other as it is. *GitHub* says that it gives only `gh`'s login and its installation.
- *Claude Code* also holds the folder of each Workspace's
  [data of Claude Code](#claude-codes-data-in-a-workspace), `claude.dataFolder`, with *Choose…*,
  and the telemetry of Claude Code, `claude.telemetry*`.
- *Git*: the git configuration of a new Workspace, `git.default`, and a form for each
  [git profile](#git-in-a-workspace), with its name, address, and signing key, kept in
  `git.profiles`. A git profile that `git.default` or a container names is not removed: the dialog
  says what names it. A change reaches a Workspace at its next start, as the section says.
- *Git sources*: the folder a Git URL is cloned into, and the [trusted sources](#trusted-sources)
  with the login of each program. A new entry gives `gh`'s login where its host is `github.com`, and
  withholds it elsewhere, until you choose otherwise.
- *Telemetry*: the collector, the protocol, each signal with whether it
  [arrives there](#telemetry-to-a-collector), and the interval of the metrics.

### Ending `brood serve`

Ctrl-C ends `brood serve` alone. The Workspaces run on with their Sessions, and the
[daemon](#the-daemon) with the forwards. `brood serve` names each as it ends, with the command that
stops it:

```text
brood serve: stopped
brood serve: these run on without it:
  Workspace hello with its Sessions; `brood stop hello` stops it
  brood daemon (pid 4711) with the forwards; `brood daemon stop` ends it
```

The UI uses only the local HTTP and WebSocket API of `brood serve`, which any other client may use
too. [`docs/API.md`](API.md) describes it.

### Telemetry to a collector

`brood serve` sends metrics, logs, and traces to an OpenTelemetry collector over OTLP, where you
name one:

```console
$ brood serve --otlp http://localhost:4318
brood serve: open http://127.0.0.1:41873/?token=3f9c…e21a
brood serve: listens on 127.0.0.1:41873
brood serve: the token is new at each start; stop with Ctrl-C
brood serve: sends telemetry over http/protobuf to http://localhost:4318/v1/traces, http://localhost:4318/v1/metrics, http://localhost:4318/v1/logs
```

Without `--otlp`, `OTEL_EXPORTER_OTLP_ENDPOINT` names the collector. Without either, the setting
`telemetry.otlp` does, and without that nothing is sent. Only an `http://` URL is sent to; another
scheme stops `brood serve` as it starts. Every signal goes to that one collector:
`OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` and its siblings are not read. These settings decide how and
what is sent, by `brood serve` and by the [software in the
Workspaces](#telemetry-of-the-workspaces-own-software) alike. No variable of this host changes
them, so a shell set up for Claude Code leaves them as you chose. A container gets each as the
variable named here:

| Setting | At first | Variable of a container |
|---|---|---|
| `telemetry.protocol` | `http/protobuf` | `OTEL_EXPORTER_OTLP_PROTOCOL`; also `http/json` or `grpc` |
| `telemetry.metrics`, `.logs`, `.traces` | `true` | `OTEL_METRICS_EXPORTER`, `OTEL_LOGS_EXPORTER`, `OTEL_TRACES_EXPORTER`: `otlp`, or `none` for `false` |
| `telemetry.metricInterval` | `60000` | `OTEL_METRIC_EXPORT_INTERVAL`, in milliseconds, at least 1000 |

Over `http/protobuf` and `http/json`, each signal goes to its path, such as `/v1/traces`. Over
`grpc`, each goes to the URL as it stands, which is usually the port 4317 of a collector, not 4318.
`OTEL_SERVICE_NAME` defaults to `brood`, and `OTEL_SDK_DISABLED=true` turns the export off
([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)).

What is sent:

| Signal | What |
|---|---|
| Metrics | each running Workspace's `container.cpu.usage`, `container.memory.usage`, `brood.container.memory.limit`, `brood.container.pids`, `container.network.io`, and `container.disk.io`, as `brood stats` counts them; `process.memory.usage` and `process.cpu.time` of `brood serve` and the brood daemon |
| Logs | each running Workspace's container log, line by line; the output of each process Session `brood serve` finds running, looking every 2 seconds, such as a long `brood exec`, and its exit; Claude Code with a prompt in the UI, from its start; the messages `brood serve` prints |
| Traces | a span per request of the API, and one per start of a Workspace in the UI, with its phases as events, without their commands or output |

The output of a terminal is never sent, since it echoes what you type. The output of a process is,
with any secret it prints. A process shorter than about 2 seconds, or one that started before `brood
serve`, is not sent. To export, `brood serve` keeps a tunnel to each running Workspace, and shows as
one more watcher of each process it reads. A collector that is down costs nothing but the data of
that time: nothing is printed, and no request waits for it
([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)).

**Set it once, or while it runs.** `brood settings telemetry.otlp http://localhost:4318`, or the
section *Telemetry* of the web UI's *Settings*, names the collector for each `brood serve`. One that
runs takes up a change of `telemetry.*` within 10 seconds, without a new start. `--otlp` and
`OTEL_EXPORTER_OTLP_ENDPOINT` win over `telemetry.otlp`: where either names the collector, a change
of the address waits until `brood serve` runs without it, while the protocol and the signals still
follow the settings
([API-settings-file-with-program-keys](adr/API-settings-file-with-program-keys.md)).

**Whether it arrives.** The same section shows the switch of the metrics, the logs, and the traces,
each with how its last export of `brood serve` went: off, nothing sent yet, arrives, or fails with
the reason. It tells of the last export alone, which for metrics is as old as their interval at
most
([OPS-one-collector-shown-per-signal](adr/OPS-one-collector-shown-per-signal.md)).

#### Telemetry of the Workspaces' own software

What Claude Code costs and which tools it calls, it alone knows. It sends that itself, once
variables of its container say so. Brood sets them in each new container where telemetry is on: the
collector, and the protocol, the signals, and the interval of the table above, as the variables
there. A collector on this host's loopback, such as `http://localhost:4318` or
`http://127.0.0.1:4317`, is `localhost` of the container too: the brood daemon listens on that
port in the container and carries each connection to the host's port, as it does for
[`hostPorts`](#ports-of-the-host). Without a port in the URL, that is 4317 for `grpc` and
4318 for the others. The daemon reaches the host at `127.0.0.1` alone, so a collector that
listens only on `::1` or on another address of `127.0.0.0/8` is out of reach of the containers. A
collector of another host is named as it stands. A Workspace on the host's
own network reaches the host's `localhost` without the daemon. The settings of Claude Code itself:

| Setting | At first | Variable |
|---|---|---|
| `claude.telemetry` | `true` | `CLAUDE_CODE_ENABLE_TELEMETRY`; with `false`, none of the ones below is set |
| `claude.telemetryTraces` | `true` | `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA`, a beta of Claude Code |
| `claude.telemetryLogInterval` | `5000` | `OTEL_LOGS_EXPORT_INTERVAL`, in milliseconds |
| `claude.telemetryRepository` | `true` | `OTEL_METRICS_INCLUDE_REPOSITORY` |

- The dialog *Settings* of the web UI has them in its sections *Telemetry* and *Claude Code*.
- A change holds for the next container; a Workspace that exists takes it up with
  [`brood rebuild`](#rebuild-a-workspace). A variable that `containerEnv` sets itself wins.
- A variable of these tables in the environment of `brood` or `brood serve` changes nothing. The
  settings alone decide them.
- Claude Code names the account of its login in what it sends, its e-mail address included. It
  sends the text of no prompt and no answer, unless a variable such as `OTEL_LOG_USER_PROMPTS`
  asks for it.
- Any process in a Workspace can send to that address, also one of a Git URL's repository.
- Without the brood daemon, what a Workspace sends to a collector on this host's loopback is lost.

## 10. When `brood up` refuses

`brood up` checks a definition before it calls the engine, and every command names the cause of
a refusal or a failure.

| Message names | Cause | Remedy |
|---|---|---|
| `uses properties brood does not interpret yet` | a property outside [chapter 6](#6-what-brood-reads-of-devcontainerjson) | remove it, or start the container another way |
| `the variable … is not interpreted by brood` | a variable outside chapter 6 | write the value out |
| `the key '…' is not interpreted by brood` | a key of `build` other than its four | remove it |
| `the run argument '…' is not interpreted by brood` | a flag of `runArgs` outside [chapter 6](#6-what-brood-reads-of-devcontainerjson) | remove it |
| `a Workspace named '<name>' already exists` | another source has that name | rename the folder, or `brood rm` the other |
| `is no Workspace name` | the folder's or repository's name breaks the rule of chapter 3 | rename the folder |
| `--logins host` | a definition reaches a login its Workspace does not get | read the definition, then add the option, or change the definition |
| `which a start allows only by name` | a Git URL's definition mounts a path of the host or reads a variable | read the definition, then add the options the message names |
| `--allow-host-command` | a Git URL's `initializeCommand` | read it, then add the option |
| `container engine's socket` | a mount of a folder that holds the socket, or a `workspaceMount` that reaches it | mount a folder without the socket; no Workspace may reach the engine |
| `the container engine failed` | the engine is not reached, or refused a call | check `DOCKER_HOST`, see [chapter 2](#ready-the-engine) |
| `no Brood Server binary` | a `brood` built from source embeds none, and no folder it names holds one | run `scripts/build-server.sh` and set `BROOD_SERVER_DIR`, or use a release's `brood` |
| `protocol version mismatch` | a Workspace runs a Brood Server of another protocol | `brood restart-server`, see [chapter 11](#11-upgrading) |

Other troubles:

- **A build fails on `RUN --mount`, a heredoc, or `COPY --link`.** That is BuildKit's syntax;
  write the Dockerfile for the classic builder.
- **The Workspace cannot write its bound folder.** The remote user takes your UID and GID only
  where [chapter 6](#6-what-brood-reads-of-devcontainerjson) says: not under rootless Docker, not
  for a root user, and not where `brood up` named the IDs as kept in the phase `not-applied`.
- **`Permission denied` on the bound folder, on a host with SELinux.** A container created
  before Brood disabled the label keeps SELinux's separation; `brood rebuild` it.
  Brood names the phase `selinux-off` for the new one
  ([chapter 6](#6-what-brood-reads-of-devcontainerjson)).
- **Claude Code is not installed.** The host has no `curl`, and the image lacks `bash`, or `curl`
  and `wget`; `brood up` named it. Install `curl` on the host, or add them to the image.
- **The web UI shows *offline*.** `brood serve` ended or was started again, and its token is new.
  Open the address it prints ([chapter 9](#9-the-web-ui-and-the-local-api)).

## 11. Upgrading

1. Download and check the new release, and replace the unpacked folder as in
   [chapter 2](#download-and-check-a-release). The folder `brood-server/` of an older release may
   go with it: a `brood` that embeds its Brood Servers takes them before that folder.

   From 0.1.0, steps 2 and 3 do not apply: its Brood Server ended with each command, and it had
   no daemon.
2. The daemon of the old version is stopped and started anew by the first `brood up`,
   `brood forward`, or `brood serve` of the new one.
3. A running Workspace still runs the Brood Server of the old version.
   `brood restart-server [<name>]` ends the old server, with its Sessions, and starts the
   new one. It names each Session before it ends it:

   ```console
   $ brood restart-server 3f2a9c81d0e4
   ending Session 1 (terminal): (login shell)
   ending brood-server <old version> (protocol <old protocol>) and its 1 Session(s)
   started brood-server <new version> (protocol <new protocol>, pid 388)
   ```

   Where the old server speaks another protocol, `brood` names both versions and refuses until
   `brood restart-server`. Where it speaks the same protocol, `brood` does not refuse, but the old
   server lacks what the new version added. From 0.2.0 to 0.12.0 the protocol stayed. The server
   of 0.2.0 lacks the calls by which a Workspace reaches the
   [ports of the host](#ports-of-the-host). Its Workspace reaches none of them until
   `brood restart-server`, and each shows the error that the server predates the call `Listen`.
   The web UI opens no file of a Workspace whose server is older than 0.7.0, also until `brood
   restart-server`.

4. A Workspace keeps the container it was created with. To take up what a new version changes in
   a container, such as its mounts or the logins of
   [chapter 5](#5-git-urls-and-the-hosts-logins), `brood rebuild` it. Its folder or clone stays.

Each release's notes on [GitHub](https://github.com/hivevm/brood/releases) say what changed.

## 12. Commands at a glance

`brood --help` and `brood <command> --help` print the full text.

| Command | What it does |
|---|---|
| `brood up <folder or url>` | start a Workspace; `--into`, `--claude`, `--no-claude`, `--gh`, `--no-gh`, `--allow-host-command`, `--allow-host-path`, `--allow-host-env`, `--logins`, `--share-logins`, `--allow-host-ports`, `--display` |
| `brood ls` | list the Workspaces |
| `brood use <name>` | make a Workspace current |
| `brood stop <name>` | stop a Workspace and keep its container; `--force` |
| `brood rebuild <name>` | replace a Workspace's container with one of its definition as it is now; `--no-cache`, `--force`, and the options of `brood up` but `--into` |
| `brood rm <name>` | remove a Workspace's container; `--force`, `--claude-data keep\|remove` |
| `brood claude-data ls` | list the folders of Claude Code's data, with their Workspaces |
| `brood claude-data rm <name>` | remove a kept folder whose Workspace is gone |
| `brood ping [<name>]` | place the Brood Server and print its Handshake |
| `brood restart-server [<name>]` | start the Brood Server of this `brood` |
| `brood shell [<name>]` | open a terminal Session |
| `brood exec [<name>] -- <command>` | run a command as a Session |
| `brood claude [<name>]` | run Claude Code; `-p <prompt>` headless |
| `brood sessions [<name>]` | list the Sessions |
| `brood attach <id> [<name>]` | attach to a Session again; `--watch` |
| `brood kill <id> [<name>]` | end a Session; `--signal` |
| `brood forward [<name>]` | show a Workspace's forwards; `--host-port` lets it reach a host port |
| `brood daemon` | hold the forwards in the foreground |
| `brood daemon status` | list the forwards the daemon holds |
| `brood daemon stop` | end the daemon and its forwards |
| `brood logins trust <source> <choice>` | give the Git URLs of a source a login |
| `brood logins untrust <source>` | take a source off the list |
| `brood settings [<key> <value>]` | list the settings, or set one; `--unset` |
| `brood serve` | serve the web UI and the local API; `--port`, `--otlp` |
| `brood stats [<name>]` | what the running Workspaces use; one in full with its peaks |
| `brood task [<label>]` | list or run a task of `.vscode/tasks.json`; `--container` |
| `brood launch [<name>]` | list or run a configuration of `.vscode/launch.json` without a debugger; `--container` |
