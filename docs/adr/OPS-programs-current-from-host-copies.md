# OPS-programs-current-from-host-copies: Brood brings Claude Code and gh into a Workspace from verified copies on the host, apart from their logins, and brings an older Claude Code up to its copy

- **Status:** 🟡 proposed
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, `brood up`, `brood rebuild`, `brood claude`, the start of a Workspace through the API, the Claude Code endpoints of the API, the start form and the chat of the web UI, and the folders `brood/claude` and `brood/gh` in the host user's cache
- **Supersedes:** [OPS-programs-installed-from-host-copies](OPS-programs-installed-from-host-copies.md)

## Context

[OPS-programs-installed-from-host-copies](OPS-programs-installed-from-host-copies.md) brings
Claude Code and `gh` into a Workspace from verified copies on the host. Its clause 2 says that
Brood leaves a program the Workspace has.

On 2026-12-25 the maintainer saw a chat whose model menu named no versions. The web UI of Claude
named "Opus 5.6" and offered *More models*. The page builds that menu from the answer of the
Workspace's Claude Code to `initialize`. So the Workspace held an older Claude Code. The Claude
Code 2.1.352 of Brood's Dev Container answers with versions and *More models*.

Two things follow from the code as it stands:

- A start never brings a Claude Code the Workspace has up to the host's copy.
- Nothing tells the user that the Workspace's Claude Code is older.

On 2026-12-26 the maintainer decided four points:

1. A start whose Workspace holds an older Claude Code installs the verified copy over it. It says
   so, as "Claude Code X → Y".
2. This holds for Claude Code alone. `gh` stays as clause 2 says.
3. A newer Claude Code stays, without a word. One whose version Brood cannot read stays too, and
   the start says so.
4. A new chat's model menu offers the kept answer of the chat before, marked as kept. Its own
   process's answer to `initialize` replaces it.

After the first code, the maintainer added two points: the start reads the version again after the
install, and says where no copy compares.

This ADR states the decision whole. Every clause keeps its number. Clauses 2, 9, 11, and 14
change, and so does the first item *Out of scope*. Point 4 is how the page shows a menu. It binds no
future choice, and so the *Enforcement* names its test alone.

The forces of the old ADR carry over:

- **Claude Code and `gh` run in each Workspace** (G-8, G-9, G-34). An image often lacks them.
- **A download in each Workspace is slow.** On 2026-12-17, Anthropic's installer loaded 450 MB in
  27 s. A local binary took 2 to 3 s.
- **Both are released in a like form.** A release folder names the current version and the
  SHA-256 of each platform's file.
- **Claude Code installs itself only online.** The same binary put by hand where `install` puts
  it runs without network.
- **`brood` speaks no HTTPS.** A TLS library would bring C code into its static build.
- **Programs and logins are chosen apart**, as the maintainer asked on 2026-12-20.
- **A Workspace is trusted with nothing beyond itself.** No Workspace may change the copy that
  another one is installed from.
- **A Definition is the user's text.** G-11 asks that Brood name what it does not act on.
- **A third program is not in sight.** Each one comes in by a decision of its own.
- **Claude Code changes fast.** Its answer to `initialize` names the models the user can choose.
  An older one hides newer models from the chat.

## Decision

We will bring Claude Code and `gh` from verified host copies, bring an older Claude Code up to
its copy, and leave their Features out.

1. **The programs.** Brood brings Claude Code and `gh`.
   - A further program must not come in without an ADR of its own.
   - That ADR may bring it by these clauses. It must name the program's release folder, its
     platforms, its Feature, and how it is installed.
2. **When.** Every start of a Workspace asks for each program apart: `brood up`, `brood rebuild`,
   and the start and the rebuild through the API.
   - `--claude` and `--no-claude`, `--gh` and `--no-gh`, and the API's `claude` and `gh` ask for
     one start. Without them, the settings `start.claude` and `start.gh` hold. Their built-in
     value is `true`.
   - The web UI's start must offer one switch for each program. Each switch must stand as its
     setting does.
   - The login shell finds `claude` on its `PATH` or at `~/.local/bin/claude`, and `gh` on its
     `PATH`.
   - Brood must leave `gh` where the Workspace has it.
   - Where the Workspace has Claude Code, Brood must read its version by `claude --version`.
   - Where that version is older than the copy of clause 3, Brood must install the copy as clause
     7 says.
   - After the install, Brood must read the version again.
   - Only where it reads the copy's version must the start name both, as "Claude Code X → Y".
   - Where it reads another, another Claude Code stands first on `PATH`, and the start must say so.
   - Brood must leave a Claude Code of the same version or a newer one, and the start must say
     nothing of it.
   - Where Brood cannot read the version, it must leave Claude Code, and the start must say why.
   - Where Brood has no copy to compare, it must leave Claude Code, and the start must say why.
   - Where a start does not ask for a program, Brood must load no copy of it and must not name it
     missing.
   - Which login the Workspace gets must not count
     ([SEC-logins-host-or-none §13](SEC-logins-host-or-none.md)).
3. **Current.** Before each install, Brood must read the current version of the program. Where the
   cache holds another version or none, Brood must load that version.
   - For Claude Code, it is the version that the channel `stable` names in
     `https://downloads.claude.ai/claude-code-releases`.
   - For `gh`, it is the latest release of `https://github.com/cli/cli/releases`.
4. **Load.** Brood must run the host's `curl` for HTTPS alone, with time limits, from a fixed
   address and without a shell.
   - A file enters the cache only where its SHA-256 is the one its release names. Claude Code names
     it in the manifest of the version, and `gh` in its file of checksums.
   - It enters by a rename, under a lock against other `brood` processes of the host user.
5. **The cache.** It is the folder `brood/claude` or `brood/gh` under `$XDG_CACHE_HOME`, else under
   `~/.cache`.
   - The host user alone may write it.
   - It keeps the SHA-256 beside each file, and one version for each platform.
   - Brood must remove an older version once a newer one lies there.
6. **Out of a Workspace's reach.** Brood must add no mount of the cache, and refuse one as below.
   Brood itself must write nothing into the cache that it read from a container.
   - Brood must refuse a mount of a Definition whose source lies in the cache or holds it, before
     any call to the engine.
   - Brood must refuse a mount that holds the host user's whole home too
     ([SEC-home-reached-by-named-folders §1](SEC-home-reached-by-named-folders.md)).
   - The home's rule makes both refusals, whatever the choice of logins.
   - It refuses the cache as part of the folder `brood` of the host user's cache, wherever it lies
     ([SEC-home-reached-by-named-folders §4](SEC-home-reached-by-named-folders.md)).
   - Brood must refuse a platform that the release does not name, so that no name a Workspace
     gives becomes a path of the host.
7. **Install.** Brood must compare the cached file with its SHA-256 before it hands the file to the
   Workspace. Both programs are installed before the create commands run.
   - **Claude Code.** Brood picks the platform by the container's architecture and C library.
   - The binary installs itself with `install stable`, as the Workspace's user, through the Brood
     Server, without the shared `CLAUDE_CONFIG_DIR`.
   - Brood must then remove the binary it handed over.
   - **`gh`.** Brood picks the platform by the container's architecture. Brood must unpack the
     archive itself, with a library that brings no C code. Brood must place the binary as root at
     `/usr/local/bin/gh`.
8. **Offline.** Where Brood cannot read the current version, it must use the cached copy and say
   that the check for a newer one failed.
   - Where `install stable` of Claude Code fails, Brood must put the binary at
     `~/.local/share/claude/versions/<version>`, and link `~/.local/bin/claude` to it.
9. **Claude Code without a copy.** The host may have no `curl`, or no copy can be loaded, kept, or
   installed. Then Brood must run Anthropic's installer in a Workspace that lacks Claude Code, and
   say why.
   - It fetches the installer whole, with `curl` or a GNU `wget`, and only then runs it with
     `bash`, on the channel `stable`.
   - It must refuse BusyBox `wget`, which checks no certificates.
   - `gh` has no such second way.
   - An older Claude Code that the copy cannot replace stays, and the start must say why.
10. **Not fatal.** Where no way brings a program, or one exceeds its time limit, Brood must name the
    reason. Where the image lacks something, Brood must name what to add. The Workspace still
    starts, and `brood up` still ends with status 0.
11. **Reported.** The start reports these phases:
    - `loading-claude` and `loading-gh` while the host loads;
    - `installing-claude` and `installing-gh` while the Workspace installs;
    - `claude-brought-up` with both versions, once the copy answers in place of an older one;
    - with either install, the reason where the copy was not checked for a newer version;
    - `claude-kept` where Claude Code stays though Brood cannot read, compare, or replace it, or
      where another stands first on `PATH`;
    - `gh-missing` where the Workspace has no `gh` after the start asked for it.

    The result reports Claude Code as `present`, `installed`, `skipped`, or `unavailable` with the
    reason. One brought up to the copy is `installed`.
12. **Features left out.** Brood must leave these Features out of a new container, whatever their
    tag or digest:
    - `ghcr.io/anthropics/devcontainer-features/claude-code`, where Brood brings Claude Code;
    - `ghcr.io/devcontainers/features/github-cli`, where Brood brings `gh`.
13. **Features kept.** Brood must keep such a Feature in two cases:
    - another Feature of the Definition names it in `dependsOn`;
    - the host cannot bring the program:
      - for Claude Code, the host holds no copy for any platform and cannot read the version of
        `stable`;
      - for `gh`, the host cannot hand over a copy for the image's platform by clauses 3, 4 and 8.
14. **Named.** The start must name each Feature left out, with the options that go with it, in the
    phase `features-replaced`. The web UI must show that phase as a warning, and so the phases
    `gh-missing` and `claude-kept`.
15. **Found afterwards.** `brood claude` and the Claude Code endpoints of the API run `claude` from
    the login shell's `PATH`, and otherwise from `~/.local/bin/claude`.

**Out of scope:**

- channels and versions other than `stable` and the latest release;
- the updates each program makes itself;
- `gh` that a Workspace has, older or not;
- a command that fills or empties the cache, and a copy shared between users of the host;
- caches for images, Features, and lifecycle commands;
- other Features that install one of the two programs, and a `RUN` line of a Dockerfile;
- `gh` as git's credential helper, its extensions, and a second way to install it;
- which program comes in third.

## Latitude

None.

## Alternatives considered

- **Leave every Claude Code the Workspace has, as before** — nothing changes. A Workspace keeps an
  old Claude Code, and its chat hides newer models without a word.
- **Only say that it is older** — the user learns it, and has to update by hand in each Workspace.
- **Bring `gh` up too** — the maintainer chose Claude Code alone. `gh` changes nothing the page
  shows.
- **Bring down a newer Claude Code to the copy** — it undoes an update the user or Claude Code
  made.
- **Replace one whose version cannot be read** — it may be a wrapper or another program of that
  name.
- **Run `claude update` in the Workspace** — it needs network in each Workspace, and loads what the
  host has already.
- **The alternatives of the old ADR** — they carry over, each with its reason. Among them are the
  installer in each Workspace, the Features added by Brood, and a TLS library.

## Sources / Prior art

- [OPS-programs-installed-from-host-copies](OPS-programs-installed-from-host-copies.md), whose
  clauses this ADR restates, with its sources.
- The backlog entry of 2026-12-25 on the chat's model menu, and ticket 21 of the plan
  `one-place-per-concept`.
- The maintainer's answers of 2026-12-26 to ticket 21.
- The code read on 2026-12-26: `crates/brood-api/src/after_start.rs`,
  `crates/brood-client/src/claude.rs`, and `crates/brood-core/src/host_copy.rs`.

## Consequences

- Positive: a start brings each Workspace's Claude Code up to the host's copy. The chat offers the
  models that copy knows.
- Positive: the start names both versions, so the user sees what changed.
- Positive: the consequences of the old ADR carry over, such as one record for both programs and
  each later Workspace's install in seconds.
- Negative / trade-offs: a start of a Workspace that has Claude Code now reads the current
  version on the host. It may load a new copy, about 300 MB.
- Negative / trade-offs: the install puts the copy at `~/.local/bin/claude`. A Claude Code that
  the login shell finds first elsewhere on its `PATH` stays first.
- Negative / trade-offs: the trade-offs of the old ADR carry over. The host keeps a copy for each
  platform, and Brood relies on the layout of two release folders.
- Negative / trade-offs: on this ADR's acceptance, each citation of the old one moves here. Every
  clause keeps its number, so a map of one line moves them.
- Follow-ups: a way to keep a Feature of one's own on purpose, and to keep an older Claude Code on
  purpose.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- The tests of the old ADR stay, for each clause it shares with this one.
- Unit tests of `after_start` check how the versions are judged. An engine test of `brood up`
  checks what clause 2 does with the Claude Code a Workspace has:
  - an older Claude Code gets the copy, and the phase names both versions;
  - one of the same version and a newer one stay, without a phase;
  - one whose version cannot be read stays, with the phase `claude-kept`.
  - Where the version read after the install is another, `claude-kept` names the `PATH`.
  - Where no copy compares, `claude-kept` says why.
- A unit test compares versions of Claude Code part by part, and reads the version that
  `claude --version` prints.
- A test of the page checks a new chat's model menu. It offers the models of the chat before,
  marked as kept, until its own Claude Code answers.
