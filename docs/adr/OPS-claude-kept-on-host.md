# OPS-claude-kept-on-host: Brood loads Claude Code once on the host and installs each Workspace from that copy

- **Status:** ⚪ superseded by [OPS-programs-brought-from-host-copies](OPS-programs-brought-from-host-copies.md)
- **Date:** 2026-12-17
- **Deciders:** Brood maintainers
- **Applies to:** `brood up`, the start of a Workspace through the API, `brood claude`, the Claude Code endpoints of the API, and the folder `brood/claude` in the host user's cache

## Context

Claude Code runs in each Workspace, and `brood up` installs it where it is missing (G-33, G-7). Where
Anthropic's installer, `https://claude.ai/install.sh`, runs in each Workspace, each one downloads
everything again, and the user waits for it.

The installer loads more than it installs. It first loads the native binary of the channel `latest`,
whatever channel it is given. That binary then installs the channel asked for, which is a second
download where the two versions differ. Measured on 2026-12-17, at about 14 MB/s:

| Install of `stable`, 2.1.345 | Received | Time |
|---|---|---|
| by the installer, through `latest`, 2.1.351 | 450 MB | 27 s |
| by a local binary of 2.1.345 | below 0.1 MB | 2 to 3 s |

The release folder `https://downloads.claude.ai/claude-code-releases` names the version of each
channel in a small file. The manifest of a version holds the SHA-256 of the binary for each
platform. The installer itself trusts both over TLS.

`install stable` asks that folder for the version too, so without network it fails, with a fixed
version and `--force` as well. The same binary put by hand where `install` puts it runs without
network. Claude Code then takes itself for a native install, and its `update` works.

`brood` speaks no HTTPS, since a TLS library would bring C code into its static build
([OPS-releases-on-version-path-tags §3](OPS-releases-on-version-path-tags.md)). The host's own
`curl` needs no such library. The maintainer chose it on 2026-12-17, and asked for a check of the
version at each use of the copy.

A coding agent or a cloned repository is trusted with nothing beyond its own Workspace. So no
Workspace may change the copy from which another one is installed.

## Decision

We will load the `stable` release of Claude Code into the host user's cache with the host's `curl`,
and install each Workspace that lacks it from there.

1. **When.** After the Brood Server is placed, `brood up` and the start through the API must check
   whether the Workspace's login shell finds `claude`. Where it finds none, they must install it.
   `brood up --no-claude`, and a start request with `"claude": false`, skip the check.
2. **Current.** Before each install, Brood must read from the release folder which version `stable`
   names. Where the cache holds another version or none, Brood must load the named one.
3. **Load.** Brood must run the host's `curl` for HTTPS alone, with time limits, from a fixed
   address and without a shell. A binary enters the cache only where its SHA-256 is the one in the
   manifest of its version. It enters by a rename, under a lock against other `brood` processes.
4. **The cache.** It is the folder `brood/claude` under `$XDG_CACHE_HOME`, else under `~/.cache`.
   The host user alone can write it. It keeps the SHA-256 beside each binary, and one version for
   each platform. Brood must remove an older version once a newer one lies there.
5. **Out of a Workspace's reach.** Brood must not mount the cache into a container, and nothing read
   from a container enters it.
6. **Install.** Brood must compare the cached binary with its SHA-256 before it hands the binary to
   the Workspace. There the binary installs itself with `install stable`, as the Workspace's user,
   through the Brood Server. Brood picks the platform by the container's architecture and C library.
   The install runs without the shared `CLAUDE_CONFIG_DIR`. Brood must then remove the binary it
   handed over.
7. **Offline.** Where Brood cannot read the version of `stable`, it must use the cached binary and
   say that the check for a newer one failed. Where `install stable` fails, Brood must put the
   binary at `~/.local/share/claude/versions/<version>`, and link `~/.local/bin/claude` to it.
8. **Without a copy.** The host may have no `curl`, or no copy can be loaded, kept, or installed.
   Then Brood must run Anthropic's installer in the Workspace and say why. It fetches the installer
   whole, with `curl` or a GNU `wget`. Only then it runs the installer with `bash`, on the channel
   `stable`. It must refuse BusyBox `wget`, which checks no certificates.
9. **Not fatal.** Where both ways fail or exceed a time limit, Brood must name the reason. Where the
   image lacks something, it must name what to add. The Workspace still starts, and `brood up` still
   ends with status 0.
10. **Reported.** The start reports the phase `loading-claude` while the host loads, and
    `installing-claude` while the Workspace installs. Its result reports Claude Code as `present`,
    `installed`, `skipped`, or `unavailable` with the reason.
11. **Found afterwards.** `brood claude` and the Claude Code endpoints of the API run `claude` from
    the login shell's `PATH`, and otherwise `~/.local/bin/claude`, where the install puts it.

**Out of scope:**

- channels and versions other than `stable`, and the updates Claude Code makes itself, also in a
  Workspace that has it already;
- a command that fills or empties the cache, and a copy shared between users of the host;
- caches for images, Features, and lifecycle commands;
- the Dev Container Feature of Claude Code.

## Latitude

None.

## Alternatives considered

- **The installer in each Workspace** — an earlier decision, on the channel `stable`. Nothing is to
  keep. It did not stand: each new Workspace loads 450 MB for a binary the host already had.
- **Anthropic's Dev Container Feature, added by Brood** — it installs Node.js 18 into the image,
  and Brood would change a Definition the user wrote.
- **Install only on request** — every new Workspace would need a step before `brood claude` works.
- **The installer asked for the exact version, or for `latest`** — an exact version still loads
  `latest` first. The channel `latest` saves the second download alone, and gives up the delay
  in which Anthropic skips releases with major regressions.
- **A helper container that loads, as for a Git URL** — it needs no `curl` on the host. It needs an
  image with one, which is a download of its own, and a way out of the container for the copy.
- **A TLS library in `brood`** — it needs nothing of the host, and brings C code or a young
  implementation into the static build for this one use.
- **The cache mounted into each Workspace** — no copy through the engine. A Workspace could then
  read the folder of the host, and a writable mount would let one change what the next one runs.
- **A copy taken out of the first Workspace** — no `curl` on the host, but a binary from a place
  that is not trusted.
- **The binary always put in place by hand** — one way for both cases. It leaves out what `install`
  records, such as the channel `stable`, so the next update moves the Workspace to `latest`.
- **No install where the version cannot be checked** — never an older version, but no Claude Code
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
- The XDG Base Directory Specification, `$XDG_CACHE_HOME` —
  <https://specifications.freedesktop.org/basedir-spec/latest/>.

## Consequences

- Positive: the second and each later Workspace gets Claude Code in seconds, and without network.
- Positive: the first one loads one binary of about 300 MB instead of 450 MB.
- Positive: an image without `curl` and `wget` gets Claude Code too, where the host has `curl`.
- Negative / trade-offs: the host keeps about 300 MB for each platform in use, and each install
  carries them through the engine's socket.
- Negative / trade-offs: Brood relies on the layout of Anthropic's release folder, which no document
  promises and the specification names as an assumption. Where it changes, clause 8 falls back to
  the installer.
- Negative / trade-offs: the same holds for the paths of clause 7. A Workspace installed that way
  follows the channel `latest` with its next update.
- Negative / trade-offs: two ways to install need tests, where one did.
- Follow-ups: how fast the binary crosses the Exec Tunnel, which the implementation measures.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- Unit tests run the load against a fake `curl`. They check that a current copy causes no download,
  and that a wrong SHA-256 enters no cache. An older version goes once a newer one lies there.
- Unit tests check the results of clauses 7 to 10. They use a fake `curl` that fails, a host without
  one, and a fake binary whose `install` fails. The tests of the installer's script stay for
  clause 8.
- The integration test `crates/brood-cli/tests/claude.rs` installs a stub from a prepared cache in
  an image without `curl` and `wget`. It checks that no mount of the container names the cache, and
  keeps the check of `present`.
