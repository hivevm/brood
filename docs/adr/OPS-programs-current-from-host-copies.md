# OPS-programs-current-from-host-copies: Brood brings Claude Code and gh into a Workspace from verified copies on the host, apart from their logins, and brings an older Claude Code up to its copy

- **Status:** 🟢 accepted
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-client/`, `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, `brood up`, `brood rebuild`, `brood claude`, the start of a Workspace through the API, the Claude Code endpoints of the API, the start form and the chat of the web UI, and the folders `brood/claude` and `brood/gh` in the host user's cache

## Context

Claude Code and `gh` run in each Workspace (G-33, G-7, G-30). G-30 asks that Brood install both
where the Workspace has none, unless the user says otherwise, whichever logins it gets, and that
the Workspace start also where that fails. An image often lacks them, and agents in a Workspace use
both. The module `host_copy` of `brood-core` serves both programs by one code path.

Forces:

- **A download in each Workspace is slow.** Anthropic's installer, `https://claude.ai/install.sh`,
  loads the native binary of the channel `latest` first, whatever channel it is given. That binary
  then installs the channel asked for, a second download where the two versions differ. Measured
  on 2026-12-17, at about 14 MB/s, an install of `stable` received 450 MB in 27 s by the installer,
  and below 0.1 MB in 2 to 3 s by a local binary. The Feature `github-cli` builds an image of its
  own for each set of Features.
- **Both are released in a like form.** Anthropic's release folder names the version of `stable`
  in a small file, and a manifest holds the SHA-256 of the binary for each platform. Each release of
  `gh` on GitHub has an archive for each platform, of about 15 MB, and a file with their SHA-256.
  The binary of `gh` names no loader, so it runs on any C library. Claude Code has a build for
  glibc and one for musl.
- **Claude Code installs itself only online.** `install stable` asks the release folder for the
  version, so without network it fails, with a fixed version and `--force` as well. The same binary
  put by hand where `install` puts it runs without network. Claude Code then takes itself for a
  native install, and its `update` works.
- **`brood` speaks no HTTPS.** A TLS library would bring C code into its static build
  ([OPS-release-is-one-static-archive](OPS-release-is-one-static-archive.md)). The host's
  own `curl` needs none. The maintainer chose it on 2026-12-17, and asked for a check of the
  version at each use of the copy.
- **Programs and logins are chosen apart.** On 2026-12-20 the maintainer asked that a start choose
  whether `gh` and Claude Code are installed and say nothing of logins
  ([SEC-logins-host-or-none-chosen §13](SEC-logins-host-or-none-chosen.md)).
- **A Workspace is trusted with nothing beyond itself.** A coding agent or a cloned repository must
  not change the copy from which another Workspace is installed. No Workspace mounts the home, under
  any choice of logins ([SEC-home-via-workspace-and-logins](SEC-home-via-workspace-and-logins.md)),
  so none reaches the cache.
- **A Definition is the user's text.** What runs then differs from what it says, and G-9 asks that
  Brood name what it does not act on.
- **A third program is not in sight.** The maintainer decided on 2026-12-22 that one may come in by
  the same clauses, but by a decision of its own: each program has its own release folder, its own
  Feature, and its own way to install.
- **Claude Code changes fast.** Its answer to `initialize` names the models the user can choose.
  An older one hides newer models from the chat.

On 2026-12-25 the maintainer saw a chat whose model menu named no versions. The web UI of Claude
named "Opus 5.6" and offered *More models*. The page builds that menu from the answer of the
Workspace's Claude Code to `initialize`. So the Workspace held an older Claude Code, and nothing
had told the user so. On 2026-12-26 the maintainer decided four points:

1. A start whose Workspace holds an older Claude Code installs the verified copy over it. It says
   so, as "Claude Code X → Y".
2. This holds for Claude Code alone. `gh` stays where the Workspace has it.
3. A newer Claude Code stays, without a word. One whose version Brood cannot read stays too, and
   the start says so.
4. A new chat's model menu offers the kept answer of the chat before, marked as kept. Its own
   process's answer to `initialize` replaces it.

After the first code, the maintainer added two points: the start reads the version again after the
install, and says where no copy compares. Point 4 is how the page shows a menu. It binds no future
choice, and so the *Enforcement* names its test alone.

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
     ([SEC-logins-host-or-none-chosen §13](SEC-logins-host-or-none-chosen.md)).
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
     ([SEC-home-via-workspace-and-logins §1](SEC-home-via-workspace-and-logins.md)).
   - The home's rule makes both refusals, whatever the choice of logins.
   - It refuses the cache as part of the folder `brood` of the host user's cache, wherever it lies
     ([SEC-home-via-workspace-and-logins §4](SEC-home-via-workspace-and-logins.md)).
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

- **Leave every program the Workspace has, Claude Code included** — an earlier decision, of
  2026-12-24. Nothing changes at a start that finds Claude Code. It did not stand: a Workspace kept
  an old Claude Code, and its chat hid newer models without a word, as the maintainer saw on
  2026-12-25.
- **Only say that it is older** — the user learns it, and has to update by hand in each Workspace.
- **Bring `gh` up too** — the maintainer chose Claude Code alone. `gh` changes nothing the page
  shows.
- **Bring down a newer Claude Code to the copy** — it undoes an update the user or Claude Code
  made.
- **Replace one whose version cannot be read** — it may be a wrapper or another program of that
  name.
- **Run `claude update` in the Workspace** — it needs network in each Workspace, and loads what the
  host has already.
- **Let a mount that holds the whole home pass, for the choice of logins to judge** — an earlier
  decision, of 2026-12-22, stated both programs in one record and let such a mount pass beside the
  refusal of the cache. It did not stand: the home's rule came to refuse each mount of the home,
  whatever the logins, and each mount that meets the folder `brood` of the host user's cache.
  Release 0.9.1 removed the check that let the home pass, and the maintainer chose that on
  2026-12-23.
- **Two records, one for each program** — an earlier decision for Claude Code, of 2026-12-17, and
  one for `gh`, of 2026-12-20, which cited the first one's clauses for its folder. Nothing to
  write. It did not stand: the design revision of 2026-12-22 found that a reader had to hold both
  records and a cross-reference to learn one rule, and that the code had since grown past what
  either one said.
- **One ADR for the cache and one for each program** — each program's install stays apart. Three
  records for one decision, and the clauses that differ are few.
- **Any further program by these clauses, without a decision** — a new program costs no ADR. Each
  program brings a release folder, a check of its SHA-256, and a Feature that Brood leaves out of
  the user's Definition. The maintainer wants to decide each one.
- **The installer in each Workspace** — an earlier decision for Claude Code, on the channel
  `stable`. Nothing is to keep. It did not stand: each new Workspace loads 450 MB for a binary the
  host already has.
- **Bring `gh` only with its login** — an earlier decision for `gh`, of 2026-12-20. Brood brought
  `gh` where the Workspace got a login of `gh`, from the host or a profile, and left the Features
  of both programs out. Nothing is loaded for a Workspace that has no use for it. It did not stand:
  the maintainer chose programs and logins apart on 2026-12-20.
- **The Features, added by Brood** — nothing to load or to keep. Each set of Features then builds an
  image of its own, and each such build loads `gh` again. The Feature of Claude Code installs
  Node.js 18, and Brood would change a Definition the user wrote.
- **Keep the Definition's Feature and bring the program only where it lacks** — the Definition
  stays as written. The maintainer chose one way for all Workspaces, and the start saves the build.
- **Leave the Feature out without a word** — an option such as `extensions` would go unseen.
- **Install only on request, or off by default** — no download unasked. Every new Workspace needs a
  step before it works, and a Workspace with the login of `gh` lacks `gh`.
- **A helper container that loads, as for a Git URL** — no `curl` on the host. It needs an image
  with one, which is a download of its own, and a way out of the container for the copy.
- **A TLS library in `brood`** — it needs nothing of the host. It brings C code or a young
  implementation into the static build for this one use.
- **The cache mounted into each Workspace, or the host's own program mounted** — no copy through
  the engine. A Workspace could read the folder of the host, a writable mount would let one change
  what the next one runs, and the host's `gh` may need the host's C library. The host may have no
  `gh` either.
- **A copy taken out of the first Workspace** — no `curl` on the host, but a binary from a place
  that is not trusted.
- **The distribution's package** — `apt`, `apk`, and `dnf` each need a way of their own, and each
  Workspace waits for it.
- **The installer asked for the exact version, or for `latest`** — an exact version still loads
  `latest` first. The channel `latest` saves the second download alone, and gives up the delay in
  which Anthropic skips releases with major regressions.
- **The binary of Claude Code always put in place by hand** — one way for both cases. It leaves out
  what `install` records, such as the channel `stable`, so the next update moves the Workspace to
  `latest`.
- **No install where the version cannot be checked** — never an older version, but no program
  without network, though a verified copy lies there.

## Sources / Prior art

- Claude Code, *Set up*, native install and release channels —
  <https://code.claude.com/docs/en/setup>, read on 2026-12-17.
- The installer itself, `https://claude.ai/install.sh`, and the files `stable` and `manifest.json`
  of its release folder, read on 2026-12-17.
- The measurement under *Context*: the installer and `install stable` of a local binary, each in an
  empty home on Debian, with the bytes counted at the network interface.
- The offline findings there: `install` and a binary put by hand, each in a network namespace
  without a connection.
- The releases of the GitHub CLI and `gh_2.108.0_checksums.txt`. The archive for x86_64 was loaded,
  its SHA-256 compared, and its binary read for a loader on 2026-12-20 —
  <https://github.com/cli/cli/releases>.
- The Feature `github-cli`, version 1.1.3, with its options `version`,
  `installDirectlyFromGitHubRelease`, and `extensions`, read on 2026-12-20 —
  <https://github.com/devcontainers/features/tree/main/src/github-cli>.
- The Feature `claude-code`, version 1.0.5, without options, read on 2026-12-20 —
  <https://github.com/anthropics/devcontainer-features/tree/main/src/claude-code>.
- The XDG Base Directory Specification, `$XDG_CACHE_HOME` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- The design revision of 2026-12-22, which found the two records of the programs to be one
  decision.
- The commits of `git log version/0.9.0..version/0.9.1`, which removed the check of a mount of the
  cache that let the home pass.
- The backlog entry of 2026-12-25 on the chat's model menu, ticket 21 of the plan
  `one-place-per-concept`, and the maintainer's answers of 2026-12-26 to that ticket.
- The code that serves both programs: `crates/brood-core/src/host_copy.rs`,
  `crates/brood-core/src/gh.rs`, `crates/brood-core/src/claude.rs`,
  `crates/brood-core/src/features.rs`, `crates/brood-core/src/home.rs`,
  `crates/brood-core/src/workspace.rs`, `crates/brood-client/src/claude.rs`, and
  `crates/brood-api/src/after_start.rs`.

## Consequences

- Positive: one record decides both programs, and a third program has a set of clauses to follow.
  It still needs the maintainer.
- Positive: the second and each later Workspace gets Claude Code in seconds, and without network.
- Positive: the first one loads one binary of Claude Code of about 300 MB instead of 450 MB.
- Positive: an image without `curl` and `wget` gets Claude Code too, where the host has `curl`.
- Positive: no Workspace binds the whole home, under any choice of logins, so none writes the
  cache. No Workspace chooses what another one installs, `gh` as root included.
- Positive: a start brings each Workspace's Claude Code up to the host's copy. The chat offers the
  models that copy knows.
- Positive: the start names both versions, so the user sees what changed.
- Negative / trade-offs: a start of a Workspace that has Claude Code reads the current version on
  the host. It may load a new copy, about 300 MB.
- Negative / trade-offs: the install puts the copy at `~/.local/bin/claude`. A Claude Code that
  the login shell finds first elsewhere on its `PATH` stays first.
- Negative / trade-offs: a Workspace without a login loads `gh` too, about 15 MB once for each
  version.
- Negative / trade-offs: where a release folder changes its layout, clause 10 holds for `gh`, and
  clause 9 falls back to the installer for Claude Code.
- Negative / trade-offs: the host keeps about 300 MB of Claude Code and 15 MB of `gh` for each
  platform in use. Brood relies on the layout of two release folders that no document promises,
  and two ways to install Claude Code need tests.
- Negative / trade-offs: each install carries the copy through the engine's socket.
- Negative / trade-offs: a Workspace that Claude Code's fallback of clause 8 installed follows the
  channel `latest` with its next update.
- Negative / trade-offs: a pinned version and an extension of the Feature `github-cli` are lost.
  The phase names them.
- Negative / trade-offs: an `install.sh` of another Feature that calls `gh` without naming it fails.
- Negative / trade-offs: a Git URL's Definition loses its Feature for `gh` without a login too.
- Negative / trade-offs: `brood` has one more dependency, to unpack gzip.
- Follow-ups: a way to keep a Feature of one's own on purpose, and to keep an older Claude Code on
  purpose; how fast the binary of Claude Code crosses the Exec Tunnel.

## Enforcement

These tests cite this ADR with a `Verifies:` marker:

- The module of tests in `crates/brood-core/src/host_copy.rs` runs the load of each program
  against a fake `curl`.
  - A current copy causes no download, and a wrong SHA-256 enters no cache.
  - An older version goes once a newer one lies there, and two loads at once load one copy.
  - A made-up platform becomes no path.
  - It checks the results of clauses 8 to 11 with a fake `curl` that fails and a host without one.
- The module of tests in `crates/brood-client/src/claude.rs` checks the install of Claude Code.
  - A fake binary whose `install` fails goes where clause 8 puts it.
  - The tests of the installer's script stand for clause 9.
  - A unit test compares versions of Claude Code part by part, and reads the version that
    `claude --version` prints.
- The module of tests in `crates/brood-core/src/gh.rs` places `gh` as root, and names an archive
  without `gh` and an unknown architecture.
- `a_feature_of_a_program_brood_brings_is_left_out_and_named_with_its_options` and
  `a_feature_another_one_needs_stays_with_the_options_of_the_definition` in
  `crates/brood-core/src/features.rs` check clauses 12 to 14.
- In `crates/brood-core/src/workspace.rs`,
  `the_feature_of_gh_is_left_out_only_where_the_host_has_a_copy_to_place` keeps a Feature that no
  copy can replace. `a_mount_of_the_home_is_refused_from_every_source_under_every_choice_of_logins`
  refuses a Definition's mount of the home.
- `broods_own_folders_outside_the_home_are_refused_as_mounts` in `crates/brood-core/src/home.rs`
  refuses a Definition's mount of the cache.
- `the_call_wins_over_the_file_and_the_file_over_the_built_in_value` in
  `crates/brood-core/src/settings.rs` checks that `--no-gh` and the setting `start.gh` keep Brood
  from loading `gh` and from leaving its Feature out.
- The module of tests in `crates/brood-api/src/after_start.rs` checks how the versions are judged.
- The engine tests of `crates/brood-cli/tests/claude.rs` cover both programs against a prepared
  cache:
  - Claude Code is installed in an image without `curl` and `wget`, and no mount of the container
    names the cache;
  - `gh` is placed without network, and a create command finds it;
  - a Workspace without a login gets `gh`, and one with `--no-gh` gets the login of `gh` and no
    `gh`.
- `an_older_claude_code_is_brought_up_to_the_hosts_copy_and_a_newer_one_stays`, an engine test
  there, checks what clause 2 does with the Claude Code a Workspace has:
  - an older Claude Code gets the copy, and the phase names both versions;
  - one of the same version and a newer one stay, without a phase;
  - one whose version cannot be read stays, with the phase `claude-kept`.
  - Where the version read after the install is another, `claude-kept` names the `PATH`.
  - Where no copy compares, `claude-kept` says why.
- Two page tests in `crates/brood-api/tests/page/mod.rs`:
  - `the_start_dialog_asks_what_to_install_and_tells_the_logins_it_does_not_ask_for` reads the two
    switches of the start and what they send;
  - `a_new_chat_marks_the_models_of_the_last_chat_until_its_own_claude_code_names_them` checks a
    new chat's model menu. It offers the models of the chat before, marked as kept, until its own
    Claude Code answers.
