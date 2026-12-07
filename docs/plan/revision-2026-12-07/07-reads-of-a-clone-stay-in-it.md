# Ticket: Every read of a clone's files stays in that clone

## What to build

`brood up <git-url>` reads files of the clone in the volume in three places: the Definition, its
lockfile, and the build's context and Dockerfile. Only the build checks each path component for a
symbolic link, through the engine's stat. The Definition and the lockfile are read through
`.devcontainer` without the check. A repository whose `.devcontainer` links into another clone
starts from that clone's Definition and lockfile.

One function reads a file or folder of a clone, refuses a symbolic link on the way, and serves
all three reads. The bounds the build applies to a URL's clone in a host folder go to the same
place. Before the code, the decision is proposed as an ADR through the `propose-adr` skill: a
Definition from a Git URL reads nothing outside its clone, links on the way refused. The ADR
records the bounds the build applies today, which go past ARC-images-built-from-dockerfile.

## Acceptance criteria

- [ ] Given a clone whose `.devcontainer` is a symbolic link to another clone's, when `brood up`
  reads its Definition, then it refuses, naming the link, and reads nothing of the other clone.
- [ ] Given the same for `devcontainer-lock.json`, then the lockfile is refused the same way.
- [ ] Given a clone whose files are no links, then its Definition, lockfile, and build read as
  before; the tests of `git_sources.rs` and of the build pass unchanged.
- [ ] Given the reads of a clone, then each goes through the one function; a search of `git.rs`
  and `build.rs` finds no other download from the volume.
- [ ] The proposed ADR is accepted by the maintainer before the code lands, and its test cites it.

## Read first

- Touches: `crates/brood-core/src/git.rs`, `crates/brood-core/src/build.rs`,
  `crates/brood-core/src/workspace.rs`, `docs/adr/`
- ARC-git-urls-cloned-by-helper; ARC-images-built-from-dockerfile; the *Threats & Forbidden
  Actions* of the specification.
- Golden path: `download_from_clone` in `git.rs`, and its test of a symbolic link in `build.rs`.
- Seam: the fake Backend's `links`, `files`, and `downloads`.

Evidence: the second review of #39 found the reads of the Definition and the lockfile unchecked;
its first round had found the build's context escaping the clone.

## Blocked by

- None (can start immediately)

## Mode

with the human: it proposes an ADR, which the maintainer accepts, and it changes how a source from
a Git URL is read, a trust boundary of the specification.
