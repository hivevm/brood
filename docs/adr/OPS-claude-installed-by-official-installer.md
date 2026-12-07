# OPS-claude-installed-by-official-installer: brood up installs Claude Code natively with Anthropic's own installer, where a Workspace lacks it

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `brood up`, the start of a Workspace through the API, `brood claude`, and the Claude Code endpoints of the API

## Context

Claude Code runs in each Workspace (G-8, G-9). VS Code brings it into a container through an
extension, which Brood does not interpret: `customizations` is ignored
([API-devcontainer-json-subset-with-features §5](API-devcontainer-json-subset-with-features.md)).
Anthropic's Dev Container Feature installs it through npm, with Node.js in the image. Brood builds
a Feature that a Definition names
([API-devcontainer-json-subset-with-features §8](API-devcontainer-json-subset-with-features.md)),
but few Definitions name this one. So without a step of its own, a Workspace has Claude Code only
where its image or its Definition brings it.

Anthropic's own installer, `https://claude.ai/install.sh`, installs a native binary of Claude Code
for the user who runs it, without Node.js. It needs `bash`, and `curl` or `wget`. It installs under
that user's home, so it must run as the Workspace's user. `brood` itself downloads nothing over
HTTPS, since a TLS library would bring C code into its static build
([OPS-releases-on-version-path-tags §3](OPS-releases-on-version-path-tags.md)). The maintainer
chose the installer in the container.

The start of a Workspace runs this install as one of its steps, beside the placement of the Brood
Server ([ARC-start-steps-in-one-place](ARC-start-steps-in-one-place.md)). The Workspace shares the
host's Claude Code login through `CLAUDE_CONFIG_DIR`
([SEC-logins-shared-with-local-sources](SEC-logins-shared-with-local-sources.md)).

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
- the Dev Container Feature of Claude Code.

## Latitude

None.

## Alternatives considered

- **The installer's download done by `brood` on the host** — `brood` would need a TLS library, and
  with it C code in a build that has none.
- **A helper container that downloads into a cache volume** — no TLS in `brood` and one download
  for every Workspace, but a mount of the volume at the creation of each container and more parts.
- **Anthropic's Dev Container Feature, added by Brood** — it installs Node.js 18 into the image,
  and Brood would change a Definition the user wrote.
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
- Follow-ups: none.

## Enforcement

A unit test of `brood-client` runs the install script against fake downloaders and a fake
installer, and checks each result of clause 4. It cites this ADR with a `Verifies:` marker. The
integration test `crates/brood-cli/tests/claude.rs` checks `present` with a stub of `claude`, and
`unavailable` in an image without `curl` and `wget`.
