# OPS-claude-installed-by-official-installer: brood up installs Claude Code natively with Anthropic's own installer, where a Workspace lacks it

- **Status:** 🟡 proposed
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `brood up`, the start of a Workspace through the API, `brood claude`, and the Claude Code endpoints of the API

## Context

Claude Code runs in each Workspace (G-8). VS Code brings it into a container through an extension,
and the Dev Container Feature of Anthropic installs it through npm, with Node.js
into the image. Brood interprets neither the extension nor Features yet
([API-brood-interprets-devcontainer-json](API-brood-interprets-devcontainer-json.md)), so a
Workspace has Claude Code only where its image brings it.

Anthropic's own installer, `https://claude.ai/install.sh`, installs a native binary of Claude Code
for the user who runs it, without Node.js. It needs `bash`, and `curl` or `wget`. It installs
under that user's home, so it must run as the Workspace's user. `brood` itself downloads nothing
over HTTPS, since a TLS library would bring C code into its static build
([OPS-releases-by-manual-workflow](OPS-releases-by-manual-workflow.md)). The maintainer chose
the installer in the container.

## Decision

We will have `brood up` run Anthropic's installer in a Workspace that lacks Claude Code, as its
user, on the stable channel.

1. **When.** After the Brood Server is placed, `brood up` and the start through the API must check
   whether the Workspace's login shell finds `claude`. Where it finds none, they must install it.
   `brood up --no-claude`, and a start request with `"claude": false`, skip the check.
2. **How.** The install runs as the Workspace's user through the Brood Server. It fetches
   `https://claude.ai/install.sh` whole, with `curl`, or with a GNU `wget` where `curl` is
   missing, and only then runs it with `bash`, on the channel `stable`. BusyBox `wget`, which
   checks no certificates, is refused. The install runs without the shared `CLAUDE_CONFIG_DIR`, so
   that it writes nothing into the host's configuration. Brood keeps no copy of the installer or
   of Claude Code.
3. **Not fatal.** The image may lack `bash` or a downloader, the install may fail or exceed a time
   limit, or the Brood Server may not run it. Brood must then name the reason, and what to add to
   the image where the image lacks it. The Workspace still starts, and `brood up` still ends with
   status 0.
4. **Reported.** The start reports the phase `installing-claude` while the installer runs. Its
   result reports Claude Code as `present`, `installed`, `skipped`, or `unavailable` with the
   reason.
5. **Found afterwards.** `brood claude` and the Claude Code endpoints of the API run `claude` from
   the login shell's `PATH`, and otherwise `~/.local/bin/claude`, where the installer puts it.

**Out of scope:**

- channels and versions other than `stable`, and the updates Claude Code makes itself;
- images without network access, and an installer kept by Brood;
- the Dev Container Feature of Claude Code, which comes with support for Features.

## Latitude

None.

## Alternatives considered

- **The installer's download done by `brood` on the host** — `brood` would need a TLS library, and
  with it C code in a build that has none.
- **A helper container that downloads into a cache volume** — no TLS in `brood` and one download
  for every Workspace, but a mount of the volume at the creation of each container and more parts.
- **Anthropic's Dev Container Feature** — it installs Node.js into the image, version 18, and Brood
  interprets no Features yet.
- **Install only on request** — every new Workspace would need a step before `brood claude` works.

## Sources / Prior art

- Claude Code, *Set up*, native install — <https://code.claude.com/docs/en/setup>.
- The installer itself, `https://claude.ai/install.sh`, and its download base
  `https://downloads.claude.ai/claude-code-releases`, read on 2026-11-29.
- `anthropics/devcontainer-features`, `src/claude-code/install.sh`, version 1.0.5.

## Consequences

- Positive: every Workspace started with Brood can run `brood claude` at once, without Node.js.
- Negative / trade-offs: a script fetched at each install runs in the Workspace, trusted as
  Anthropic's own over TLS.
- Negative / trade-offs: an image without `bash` and a downloader gets no Claude Code.
- Negative / trade-offs: a first `brood up` takes longer by the download of Claude Code, some
  hundred megabytes.
- Follow-ups: Features, with the one of Claude Code.

## Enforcement

A unit test of `brood-client` runs the install script against fake downloaders and a fake
installer, and checks each result of clause 4. An integration test checks `present` with a stub of
`claude` and `unavailable` in an image without `curl` and `wget`. Both cite this ADR with a
`Verifies:` marker.
