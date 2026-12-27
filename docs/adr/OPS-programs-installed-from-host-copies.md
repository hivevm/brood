# OPS-programs-installed-from-host-copies: Brood brings Claude Code and gh into a Workspace from verified copies on the host, apart from their logins

- **Status:** ⚪ superseded by [OPS-programs-current-from-host-copies](OPS-programs-current-from-host-copies.md)
- **Date:** 2026-12-24
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, `brood up`, `brood rebuild`, `brood claude`, the start of a Workspace through the API, the Claude Code endpoints of the API, the start form of the web UI, and the folders `brood/claude` and `brood/gh` in the host user's cache
- **Supersedes:** [OPS-programs-brought-from-host-copies](OPS-programs-brought-from-host-copies.md)

## Context

[OPS-programs-brought-from-host-copies](OPS-programs-brought-from-host-copies.md), accepted on
2026-12-22, brings Claude Code and `gh` into a Workspace from verified copies on the host. Its
clause 6 lets a mount pass that holds the host user's whole home, for the choice of logins to
judge, and cites [SEC-logins-sourced-per-program](SEC-logins-sourced-per-program.md) for that.
The code no longer does so:

- [SEC-home-mounted-by-named-folders](SEC-home-mounted-by-named-folders.md), accepted on
  2026-12-22, refuses each mount of the home, whatever the logins. It refuses each mount that
  meets the folder `brood` of the host user's cache too, wherever it lies.
- Release 0.9.1 removed `refuse_copy` in `crates/brood-core/src/claude.rs`, the check of a mount
  of the cache that let the home pass. The home's rule runs before it, and it refused first every
  mount that check would refuse. On 2026-12-23 the maintainer chose to remove it, and pull
  request #121 merged that.

This ADR states the decision whole, as the code does it now. Every clause keeps its number.
Clause 6 refuses a mount of the whole home by the home's rule, and names that rule for the cache.
*Consequences* no longer names the gap that the home's rule closed. Nothing else of the decision
changes. What follows is the context of the old ADR.

Two accepted ADRs decide one thing for two programs.
[OPS-claude-kept-on-host](OPS-claude-kept-on-host.md) brings Claude Code from a copy on the host,
and [OPS-gh-installed-without-login](OPS-gh-installed-without-login.md) brings `gh` the same way,
citing the first one's clauses for its folder. The module `host_copy` of `brood-core` serves both
programs by one code path. The design revision of 2026-12-22 found that a reader has to hold both
ADRs to learn one rule, and that the code had since grown past what either one says.
[OPS-programs-brought-from-host-copies](OPS-programs-brought-from-host-copies.md) superseded both,
and stated the decision whole. It changed nothing the code did.

Forces:

- **Claude Code and `gh` run in each Workspace** (G-33, G-7, G-30). An image often lacks them, and
  agents in a Workspace use both.
- **A download in each Workspace is slow.** Anthropic's installer loads the channel `latest` first,
  whatever channel it is given: measured on 2026-12-17, 450 MB and 27 s for `stable`, against
  2 to 3 s from a local binary. The Feature `github-cli` builds an image of its own for each set of
  Features.
- **Both are released in a like form.** Anthropic's release folder names the version of `stable`
  in a small file, and a manifest holds the SHA-256 of the binary for each platform. Each release of
  `gh` on GitHub has an archive for each platform, of about 15 MB, and a file with their SHA-256.
  The binary of `gh` names no loader, so it runs on any C library. Claude Code has a build for
  glibc and one for musl.
- **Claude Code installs itself only online.** `install stable` asks the release folder for the
  version, so without network it fails, with a fixed version and `--force` as well. The same binary
  put by hand where `install` puts it runs without network. Claude Code then takes itself for a
  native install, and its `update` works.
- **`brood` speaks no HTTPS.** A TLS library would bring C code into its static build. The host's
  own `curl` needs none.
- **Programs and logins are chosen apart.** On 2026-12-20 the maintainer asked that a start choose
  whether `gh` and Claude Code are installed and say nothing of logins
  ([SEC-logins-sourced-per-program §13](SEC-logins-sourced-per-program.md)).
- **A Workspace is trusted with nothing beyond itself.** A coding agent or a cloned repository must
  not change the copy from which another Workspace is installed. A Workspace that the user gave
  the whole home under the host's logins was the one exception, until the home's rule refused
  each mount of the home.
- **A Definition is the user's text.** What runs then differs from what it says, and G-9 asks that
  Brood name what it does not act on.
- **A third program is not in sight.** The maintainer decided on 2026-12-22 that one may come in by
  the same clauses, but by a decision of its own: each program has its own release folder, its own
  Feature, and its own way to install.

## Decision

We will bring Claude Code and `gh` into a Workspace from verified copies on the host, and leave out
the Features that would install them.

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
   - Brood must leave a program the Workspace has. The login shell finds `claude` on its `PATH`
     or at `~/.local/bin/claude`, and `gh` on its `PATH`.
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
   - The home's rule makes both refusals, whatever the choice of logins. It refuses the cache as
     part of the folder `brood` of the host user's cache, wherever it lies
     ([SEC-home-reached-by-named-folders §4](SEC-home-reached-by-named-folders.md)).
   - Brood must refuse a platform that the release does not name, so that no name a Workspace
     gives becomes a path of the host.
7. **Install.** Brood must compare the cached file with its SHA-256 before it hands the file to the
   Workspace. Both programs are installed before the create commands run.
   - **Claude Code.** Brood picks the platform by the container's architecture and C library. The
     binary installs itself with `install stable`, as the Workspace's user, through the Brood
     Server, without the shared `CLAUDE_CONFIG_DIR`. Brood must then remove the binary it handed
     over.
   - **`gh`.** Brood picks the platform by the container's architecture. Brood must unpack the
     archive itself, with a library that brings no C code. Brood must place the binary as root at
     `/usr/local/bin/gh`.
8. **Offline.** Where Brood cannot read the current version, it must use the cached copy and say
   that the check for a newer one failed.
   - Where `install stable` of Claude Code fails, Brood must put the binary at
     `~/.local/share/claude/versions/<version>`, and link `~/.local/bin/claude` to it.
9. **Claude Code without a copy.** The host may have no `curl`, or no copy can be loaded, kept, or
   installed. Then Brood must run Anthropic's installer in the Workspace and say why.
   - It fetches the installer whole, with `curl` or a GNU `wget`, and only then runs it with
     `bash`, on the channel `stable`.
   - It must refuse BusyBox `wget`, which checks no certificates.
   - `gh` has no such second way.
10. **Not fatal.** Where no way brings a program, or one exceeds its time limit, Brood must name the
    reason. Where the image lacks something, Brood must name what to add. The Workspace still
    starts, and `brood up` still ends with status 0.
11. **Reported.** The start reports these phases:
    - `loading-claude` and `loading-gh` while the host loads;
    - `installing-claude` and `installing-gh` while the Workspace installs, with the reason where
      the copy was not checked for a newer version;
    - `gh-missing` where the Workspace has no `gh` after the start asked for it.

    The result reports Claude Code as `present`, `installed`, `skipped`, or `unavailable` with the
    reason.
12. **Features left out.** Brood must leave these Features out of a new container, whatever their
    tag or digest:
    - `ghcr.io/anthropics/devcontainer-features/claude-code`, where Brood brings Claude Code;
    - `ghcr.io/devcontainers/features/github-cli`, where Brood brings `gh`.
13. **Features kept.** Brood must keep such a Feature in two cases:
    - another Feature of the Definition names it in `dependsOn`;
    - the host cannot bring the program. For Claude Code, the host holds no copy for any platform
      and cannot read the version of `stable`. For `gh`, the host cannot hand over a copy for the
      image's platform by clauses 3, 4 and 8.
14. **Named.** The start must name each Feature left out, with the options that go with it, in the
    phase `features-replaced`. The web UI must show that phase as a warning, and so the phase
    `gh-missing`.
15. **Found afterwards.** `brood claude` and the Claude Code endpoints of the API run `claude` from
    the login shell's `PATH`, and otherwise from `~/.local/bin/claude`.

**Out of scope:**

- channels and versions other than `stable` and the latest release, and the updates each program
  makes itself, also in a Workspace that has it already;
- a command that fills or empties the cache, and a copy shared between users of the host;
- caches for images, Features, and lifecycle commands;
- other Features that install one of the two programs, and a `RUN` line of a Dockerfile;
- `gh` as git's credential helper, its extensions, and a second way to install it;
- which program comes in third.

## Latitude

None.

## Alternatives considered

- **Keep the two ADRs** — nothing to write. A reader holds two records and a cross-reference for
  one rule, and the parts the code added since stay in neither.
- **One ADR for the cache and one for each program** — each program's install stays apart. Three
  records for one decision, and the clauses that differ are few.
- **Any further program by these clauses, without a decision** — a new program costs no ADR. Each
  program brings a release folder, a check of its SHA-256, and a Feature that Brood leaves out of
  the user's Definition. The maintainer wants to decide each one.
- **The installer in each Workspace** — an earlier decision for Claude Code. Each new Workspace
  loads 450 MB for a binary the host already has.
- **Bring `gh` only with its login** — an earlier decision for `gh`. The maintainer chose programs
  and logins apart.
- **The Features, added by Brood** — nothing to load or to keep. Each set of Features then builds an
  image of its own. The Feature of Claude Code installs Node.js 18, and Brood would change a
  Definition the user wrote.
- **Keep the Definition's Feature and bring the program only where it lacks** — the Definition
  stays as written. The maintainer chose one way for all Workspaces, and the start saves the build.
- **Leave the Feature out without a word** — an option such as `extensions` would go unseen.
- **Install only on request, or off by default** — every new Workspace needs a step before it works,
  and a Workspace with the login of `gh` lacks `gh`.
- **A helper container that loads, as for a Git URL** — no `curl` on the host. It needs an image
  with one, which is a download of its own, and a way out of the container for the copy.
- **A TLS library in `brood`** — it brings C code or a young implementation into the static build
  for this one use.
- **The cache mounted into each Workspace, or the host's own program mounted** — no copy through
  the engine. A Workspace could read the folder of the host, a writable mount would let one change
  what the next one runs, and the host's `gh` may need the host's C library.
- **A copy taken out of the first Workspace** — a binary from a place that is not trusted.
- **The distribution's package** — `apt`, `apk`, and `dnf` each need a way of their own.
- **The installer asked for the exact version, or for `latest`** — an exact version still loads
  `latest` first. The channel `latest` saves the second download alone, and gives up the delay in
  which Anthropic skips releases with major regressions.
- **The binary of Claude Code always put in place by hand** — one way for both cases. It leaves out
  what `install` records, such as the channel `stable`, so the next update moves the Workspace to
  `latest`.
- **No install where the version cannot be checked** — no program without network, though a
  verified copy lies there.

## Sources / Prior art

- [OPS-claude-kept-on-host](OPS-claude-kept-on-host.md) and
  [OPS-gh-installed-without-login](OPS-gh-installed-without-login.md), with their sources: the
  measurement of the installer, Anthropic's release folder and the setup of Claude Code, the
  releases of the GitHub CLI, the Features `github-cli` 1.1.3 and `claude-code` 1.0.5, and the XDG
  Base Directory Specification.
- The code that serves both programs, read on 2026-12-22: `crates/brood-core/src/host_copy.rs`,
  `crates/brood-core/src/gh.rs`, `crates/brood-core/src/claude.rs`,
  `crates/brood-core/src/features.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-client/src/claude.rs`, and `crates/brood-api/src/after_start.rs`.
- The design revision of 2026-12-22, which found the two ADRs to be one decision.
- [OPS-programs-brought-from-host-copies](OPS-programs-brought-from-host-copies.md), whose clauses
  this ADR restates.
- The code read on 2026-12-24, at release 0.9.1: `crates/brood-core/src/home.rs` and
  `crates/brood-core/src/workspace.rs`, with the commits of `git log version/0.9.0..version/0.9.1`.

## Consequences

- Positive: one record decides both programs, so a session reads one ADR where it read two.
- Positive: what the code added since the two ADRs, such as the refused mount of the cache and the
  phases of `gh`, now stands in a decision.
- Positive: a third program has a set of clauses to follow, and still needs the maintainer.
- Positive: the second and each later Workspace gets Claude Code in seconds, and without network.
- Positive: the first one loads one binary of Claude Code of about 300 MB instead of 450 MB.
- Positive: an image without `curl` and `wget` gets Claude Code too, where the host has `curl`.
- Negative / trade-offs: a Workspace without a login loads `gh` too, about 15 MB once for each
  version.
- Negative / trade-offs: where a release folder changes its layout, clause 10 holds for `gh`, and
  clause 9 falls back to the installer for Claude Code.
- Negative / trade-offs: the trade-offs of the two ADRs carry over. The host keeps about 300 MB of
  Claude Code and 15 MB of `gh` for each platform in use. Brood relies on the layout of two release
  folders that no document promises, and two ways to install Claude Code need tests.
- Negative / trade-offs: each install carries the copy through the engine's socket.
- Negative / trade-offs: a Workspace that Claude Code's fallback of clause 8 installed follows the
  channel `latest` with its next update.
- Negative / trade-offs: a pinned version and an extension of the Feature `github-cli` are lost.
  The phase names them.
- Negative / trade-offs: an `install.sh` of another Feature that calls `gh` without naming it fails.
- Negative / trade-offs: a Git URL's Definition loses its Feature for `gh` without a login too.
- Negative / trade-offs: `brood` has one more dependency, to unpack gzip.
- Positive: no Workspace binds the whole home, under any choice of logins, so none writes the
  cache. The gap that the old ADR named here, a Workspace that chooses what another one installs,
  `gh` as root included, is closed
  ([SEC-home-reached-by-named-folders](SEC-home-reached-by-named-folders.md)).
- Negative / trade-offs: on the acceptance of
  [OPS-programs-brought-from-host-copies](OPS-programs-brought-from-host-copies.md), each citation
  of the two ADRs it superseded moved to it. A map moved most of them, but these needed a hand:
  - `OPS-gh-installed-without-login §2` splits into clauses 3 to 6, in
    `crates/brood-core/src/claude.rs` and `crates/brood-core/src/gh.rs`;
  - `crates/brood-api/src/after_start.rs` cites a range of the same ADR, its clauses 1 to 4;
  - a bare clause number without an identifier, in `crates/brood-core/src/host_copy.rs` and
    `crates/brood-client/src/claude.rs`, follows the old numbering and no map finds it.
- Follow-ups: a way to keep a Feature of one's own on purpose; how fast the binary of Claude Code
  crosses the Exec Tunnel.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- Unit tests of `host_copy` run the load of each program against a fake `curl`. They check that a
  current copy causes no download, and that a wrong SHA-256 enters no cache. An older version goes
  once a newer one lies there, two loads at once load one copy, and a made-up platform becomes no
  path.
- Unit tests check the results of clauses 8 to 11. They use a fake `curl` that fails, a host
  without one, and a fake binary whose `install` fails. The tests of the installer's script stay for
  clause 9.
- Unit tests of `brood-core` refuse a Definition's mount of the cache, and place `gh` as root. They
  leave out each of the two Features and name it with its options. They keep one that another
  Feature needs, and one that no copy can replace.
- Unit tests check that `--no-gh` and the setting `start.gh` keep Brood from loading `gh` and from
  leaving its Feature out.
- The integration test `crates/brood-cli/tests/claude.rs` covers both programs against a prepared
  cache:
  - it installs Claude Code in an image without `curl` and `wget`, and checks that no mount of the
    container names the cache;
  - it places `gh` without network, and a create command finds it;
  - a Workspace without a login gets `gh`, and one with `--no-gh` gets the login of `gh` and no
    `gh`.
- A test of the page reads the two switches of the start and what they send.
