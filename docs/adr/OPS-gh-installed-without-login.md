# OPS-gh-installed-without-login: Brood installs gh from a copy on the host where a start asks for it, whether or not the Workspace gets its login

- **Status:** ⚪ superseded by [OPS-programs-brought-from-host-copies](OPS-programs-brought-from-host-copies.md)
- **Date:** 2026-12-20
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, `brood up`, the start of a Workspace through the API, and the folder `brood/gh` in the host user's cache
- **Supersedes:** [OPS-gh-kept-on-host](OPS-gh-kept-on-host.md)

## Context

An image often lacks `gh`, and agents in a Workspace use it. Until now, Brood brought `gh` only
where the Workspace got its login. On 2026-12-20 the maintainer asked that the start of a Workspace
choose whether `gh` and Claude Code are installed, and say nothing of logins. So the installation of
`gh` needs a rule of its own, as that of Claude Code has one.

Forces:

- **Claude Code has a way already.** Brood loads it once on the host with the host's `curl`, checks
  its SHA-256, and installs each Workspace from there
  ([OPS-claude-kept-on-host](OPS-claude-kept-on-host.md)).
- **`gh` is of use without a login.** A user can sign in inside the Workspace, and `gh` reads a
  token from a variable.
- **`gh` is released in a like form.** Each release on GitHub has an archive for each platform, of
  about 15 MB, and a file with their SHA-256. The binary of version 2.108.0 for x86_64 names no
  loader, so it runs on any C library.
- **The Feature is slow.** A Definition with `github-cli` runs its `install.sh` into an image of its
  own, once for each set of Features.
- **A Feature may be needed by another.** A Feature names those it needs in `dependsOn`.
- **A Definition is the user's text.** What runs then differs from what it says, and G-11 asks that
  Brood name what it does not act on.

## Decision

We will install `gh` from a copy that Brood keeps on the host, and leave out a Definition's Feature
for a program that Brood brings.

1. **When.** Brood must bring `gh` where the start asks for it, and leave a `gh` that the
   Workspace's login shell finds already.
   - `brood up --gh` and `--no-gh`, and the API's `gh`, ask for one start. Without them, the setting
     `start.gh` holds, whose built-in value is `true`.
   - The web UI's start must offer one switch for `gh` and one for Claude Code. Each must stand as
     its setting does.
   - Where Brood is not asked to bring `gh`, it must load no copy and must not name a missing `gh`.
   - Which login the Workspace gets must not count
     ([SEC-logins-sourced-per-program §13](SEC-logins-sourced-per-program.md)).
2. **Load.** Brood must read the version of the latest release and load the archive of the
   container's platform from `https://github.com/cli/cli/releases`.
   - The folder `brood/gh` follows [OPS-claude-kept-on-host §3](OPS-claude-kept-on-host.md) to
     clause 5 there. These decide the host's `curl`, the check of the SHA-256, the rename, the lock,
     and that no container mounts the folder.
   - Brood must unpack the archive itself, with a library that brings no C code.
3. **Install.** Brood must place the binary as root at `/usr/local/bin/gh`, before the create
   commands run.
4. **Offline.** Where the version cannot be read, Brood must use the copy it has and say so.
5. **Not fatal.** Where no copy can be loaded or placed, Brood must name the reason and start the
   Workspace all the same.
6. **Features left out.** Brood must leave these Features out of a new container, whatever their tag
   or digest:
   - `ghcr.io/devcontainers/features/github-cli`, where Brood brings `gh`;
   - `ghcr.io/anthropics/devcontainer-features/claude-code`, where Brood installs Claude Code.
7. **Features kept.** Brood must keep such a Feature in two cases. Another Feature of the Definition
   names it in `dependsOn`, or the host holds no copy to place and can load none.
8. **Named.** The start must name each Feature left out, with the options that go with it, in the
   phase `features-replaced`. The web UI must show that phase as a warning.

**Out of scope:**

- other Features that install one of the two programs, and a `RUN` line of a Dockerfile;
- `gh` as git's credential helper, its extensions, and its updates;
- a choice of its version.

## Latitude

None.

## Alternatives considered

- **Bring `gh` only with its login** — an earlier decision. Nothing is loaded for a Workspace that
  has no use for it. It did not stand: the maintainer wants to choose programs and logins apart.
- **Off by default** — no download unasked. Then a Workspace with the login of `gh` would lack `gh`
  after the update.
- **Brood adds the Feature `github-cli` to each Definition** — nothing to load or to keep. Each set
  of Features then builds an image of its own, and each such build loads `gh` again.
- **Mount the host's `gh`** — no download. The host may have none, or one that needs the host's C
  library.
- **The distribution's package** — `apt`, `apk`, and `dnf` each need a way of their own, and each
  Workspace waits for it.
- **Keep the Definition's Feature and bring `gh` only where it lacks** — the Definition stays as
  written. The maintainer chose one way for all Workspaces, and the start saves the build.
- **Leave the Feature out without a word** — an option such as `extensions` would go unseen.

## Sources / Prior art

- The releases of the GitHub CLI and `gh_2.108.0_checksums.txt`. The archive for x86_64 was loaded,
  its SHA-256 compared, and its binary read for a loader on 2026-12-20 —
  <https://github.com/cli/cli/releases>.
- The Feature `github-cli`, version 1.1.3, with its options `version`,
  `installDirectlyFromGitHubRelease`, and `extensions`, read on 2026-12-20 —
  <https://github.com/devcontainers/features/tree/main/src/github-cli>.
- The Feature `claude-code`, version 1.0.5, without options, read on 2026-12-20 —
  <https://github.com/anthropics/devcontainer-features/tree/main/src/claude-code>.

## Consequences

- Positive: each Workspace has `gh` unless the user says otherwise, whatever its image holds.
- Negative / trade-offs: a Git URL's Workspace without a login loads `gh` too, about 15 MB once for
  each version.
- Negative / trade-offs: a Git URL's Definition loses its Feature for `gh` without a login too.
- Positive: a Definition with one of the two Features starts without building it in.
- Negative / trade-offs: a pinned version and an extension of the Feature are lost. The phase names
  them.
- Negative / trade-offs: an `install.sh` of another Feature that calls `gh` without naming it fails.
- Negative / trade-offs: Brood relies on the names of the files in a release of `gh`. Where they
  change, clause 5 holds.
- Negative / trade-offs: `brood` gets one more dependency, to unpack gzip.
- Follow-ups: a way to keep a Feature of one's own on purpose.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- Unit tests run the load against a fake `curl`. They check that a wrong SHA-256 enters no cache,
  and that a current copy causes no download.
- Unit tests of `brood-core` leave out each of the two Features and name it with its options. They
  keep one that another Feature needs, and one that no copy can replace.
- An integration test starts an image without `gh` from a prepared cache, and runs `gh --version` in
  it.
- Unit tests check that `--no-gh` and the setting `start.gh` keep Brood from loading `gh` and from
  leaving its Feature out.
- An integration test starts a Workspace without a login and finds `gh` in it. With `--no-gh`, it
  finds the login of `gh` and no `gh`.
- A test of the page reads the two switches of the start and what they send.
