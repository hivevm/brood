# ARC-features-fetched-and-committed: A helper container with ORAS fetches a Feature into a volume, and a committed container installs it into a cached image

- **Status:** 🟢 accepted
- **Date:** 2026-11-29
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-devcontainer/`, every command that starts a Workspace from a definition with Features

## Context

A definition may name a Feature from an OCI registry
([API-definition-subset-grown-by-adrs §8](API-definition-subset-grown-by-adrs.md)).
Its `install.sh` runs as root during an image build, and the Workspace starts from the image
that results. The base image is the Definition's `image`, or the image Brood built from its
Dockerfile ([ARC-images-built-from-dockerfile §6](ARC-images-built-from-dockerfile.md)).

`brood` is linked static with rust-lld and no C toolchain, and holds no TLS library. It downloads
nothing over HTTPS itself. A Git URL reaches Brood through a short-lived helper container
([ARC-git-urls-cloned-by-helper §1](ARC-git-urls-cloned-by-helper.md)). The engine's API writes
no file into a volume by itself.

A Feature is an OCI artifact. Its manifest has one layer of the media type
`application/vnd.devcontainers.layer.v1+tar`, a tarball `devcontainer-feature-<id>.tgz`. A tag
such as `:1` is moved by its publisher, so it resolves to a digest only when asked. The registry
`ghcr.io` serves public Features to an anonymous token.

The Backend speaks the Docker API on Docker, Podman, and Kiri alike (Q-4). The API builds an
image in two ways. A commit turns a container into an image. A build runs a Dockerfile on a tar
context sent with the call, on Docker through BuildKit or the classic builder, on Podman through
Buildah.

The installing container is also where the remote user takes the host user's IDs, before the
first `install.sh`
([ARC-host-ids-for-remote-user §4](ARC-host-ids-for-remote-user.md),
[ARC-host-ids-for-remote-user §7](ARC-host-ids-for-remote-user.md)). The helpers that fetch and
install bind no host path, so they keep the engine's SELinux separation
([SEC-selinux-off-and-no-relabel §3](SEC-selinux-off-and-no-relabel.md)).

Installing a Feature takes minutes: the GitHub CLI Feature adds an apt repository and installs a
package. A second Workspace of an equal definition must not pay that again.

## Decision

We will fetch a Feature into a volume with an ORAS helper, and commit the container that ran its
`install.sh` to a cached image.

1. **Helper.** `brood-core` must fetch with a container of the image
   `ghcr.io/oras-project/oras`, named with its digest in `brood-core`. A change of the digest is a
   reviewed change. The helper runs as root, is removed once it ended, and fetches anonymously.
2. **Digest.** Without a digest from the lockfile, the helper resolves the reference's tag to a
   digest with `oras resolve`, each time a Workspace starts.
3. **Fetch.** The helper pulls the Feature by its digest with `oras pull` into the subfolder
   `<hex of the digest>` of the volume `brood-features`, and unpacks its tarball there. A
   subfolder that holds an unpacked Feature is reused without fetching. A fetch that fails ends
   `brood up` with the helper's message and leaves no subfolder behind.
4. **Reading.** Brood must read the `devcontainer-feature.json` of each Feature and of its
   dependencies from the volume, through the engine's archive API. It must refuse what
   [API-definition-subset-grown-by-adrs §11](API-definition-subset-grown-by-adrs.md)
   refuses before anything is installed.
5. **Tag.** The derived image's tag is `brood-features:<hash>`, a SHA-256 over what it was
   built from. That is the base image's id, the container and remote users, and the digest and
   options of each Feature, in the order installed. Where the engine holds that tag, Brood must
   start from it and install nothing.
6. **Install.** Otherwise Brood must create one container of the base image with the volume
   mounted read-only. It keeps the image's user, so that the commit keeps it too. In it, Brood
   runs each Feature's `install.sh` as root, in the order installed. Each runs from a copy of
   its own, with its options and with `_REMOTE_USER`, `_CONTAINER_USER`, `_REMOTE_USER_HOME`,
   and `_CONTAINER_USER_HOME`, and the copy is removed after it. The container gets no socket of
   the engine (Q-1).
7. **Commit.** Brood must commit that container to the tag of clause 5 and then remove it. The
   image keeps the base image's user, entrypoint, command, working directory, and labels. Its
   environment is the base image's with each Feature's `containerEnv` added in the order
   installed. As a Dockerfile's `ENV` does, `${NAME}` and `$NAME` in a value take the value so
   far. A form with a modifier, such as `${NAME:-x}`, must be refused by the Feature and the
   variable. The image carries the label `brood.features` with the digest reference of each
   Feature.
8. **Failure.** An `install.sh` that fails ends `brood up` with its output and exit status. The
   container is removed, and no tag is written.

**Out of scope:**

- private registries, which need credentials in the helper;
- removing derived images and Features the engine and the volume hold;
- writing or updating `devcontainer-lock.json`;
- a Backend other than the Docker API, which may build otherwise.

## Latitude

None.

## Alternatives considered

- **A helper of curl with a script of Brood's own** — the same image vendor as the git helper is
  possible, but Brood would carry the registry's token flow, the manifest, and the blob fetch as
  a script of its own, with more to test.
- **A registry client built into `brood`** — needs TLS in a static binary built without a C
  toolchain, and the Feature must still reach a container through the engine.
- **The engine's build with a generated Dockerfile** — uses the engine's layer cache, but the
  Feature must first leave the volume for a tar context, and BuildKit and Buildah differ in what
  they accept.
- **Install into each Workspace's container at its start** — no image to manage, but every
  Workspace pays the minutes of the install again.
- **A tag named after the definition's folder** — two folders of an equal definition would build
  twice, and one folder's changed Feature would reuse a stale image.

## Sources / Prior art

- The distribution of Features through OCI registries, their media types and tags:
  <https://containers.dev/implementors/features-distribution/>.
- Features, `install.sh` run as root, and its variables:
  <https://containers.dev/implementors/features/>.
- ORAS, its `resolve` and `pull`: <https://oras.land/docs/>; its image, built on Alpine with
  `ca-certificates`: <https://github.com/oras-project/oras/pkgs/container/oras>.
- Docker Engine API 1.45, `POST /commit` —
  <https://docs.docker.com/reference/api/engine/version/v1.45/#tag/Image/operation/ImageCommit>.
- The `devcontainer` CLI, which builds Features through a generated Dockerfile:
  <https://github.com/devcontainers/cli>.

## Consequences

- Positive: a Feature installs without TLS in `brood` and without Node.js on the host.
- Positive: a second Workspace of an equal definition starts from the cached image.
- Positive: the commit works the same on every engine of Q-4, without a build context.
- Negative / trade-offs: the ORAS image is one more image in the supply chain, from a second
  vendor next to the git helper.
- Negative / trade-offs: a tag without a lockfile costs a registry call on every start.
- Negative / trade-offs: one layer for all Features, without the engine's layer cache. A changed
  Feature installs them all again, and derived images stay until the user removes them.
- Negative / trade-offs: the metadata of every Feature is read on each start, to know its
  dependencies before the tag; a few short helper containers each time.
- Negative / trade-offs: the Backend carries a commit and an image's inspection, which a
  Kubernetes Backend cannot offer in the same way.
- Follow-ups: removing derived images and Features no Workspace uses.
- Follow-ups: private registries through the host's credentials.

## Enforcement

Each of these tests cites this ADR with a `Verifies:` marker:

- The engine test in `crates/brood-cli/tests/workspaces.rs` installs the GitHub CLI Feature into a
  Workspace and finds `gh` on its user's `PATH`. It then starts a second folder of an equal
  definition from the same image without a second install.
- The unit tests of `brood-core` in `crates/brood-core/src/features.rs` and
  `crates/brood-core/src/workspace.rs` check the tag's hash and the helper's commands on the fake
  Backend. They start from a tag that another start committed first.
