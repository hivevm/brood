# ARC-images-built-from-dockerfile: Brood builds a definition's Dockerfile through the engine's API, tagged by a hash of its inputs

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace

## Context

A Definition may build its image from a Dockerfile, with `build.dockerfile` in
`devcontainer.json`. Several projects of the maintainer do so. Their Dockerfiles install the
system packages of Tauri and of Android, or copy a binary from another image with `COPY --from`.
`brood up` builds such an image, and starts later Workspaces from it while what it is built from
is unchanged (G-10). A property outside the subset Brood interprets is refused by name (G-9).

Brood reaches the engine through its Backend, the Docker API
([ARC-backends-open-to-new-operations](ARC-backends-open-to-new-operations.md)), with every engine
of Q-4. It installs Features by running their `install.sh` in a container and committing it, under a
tag that hashes what the image was built from
([ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md)). Neither needs a CLI
on the host.

The Docker API builds an image from a tar archive of the build context. It takes the Dockerfile's
path in the archive, build arguments, and a target stage. Its classic builder runs on Docker and
on Podman's compatible API. BuildKit, the other builder, answers that endpoint on Docker alone,
and adds syntax such as `RUN --mount`. The Dev Container specification names six keys of
`build`: `dockerfile`, `context`, `args`, `target`, `cacheFrom`, and `options`. Both paths are
relative to the `devcontainer.json`.

A build of an image such as one with the Android SDK takes minutes. A Workspace that starts
again, or a second Workspace of the same source, needs no new build while nothing it is built
from changed. For a Git URL, Brood reads the context, the Dockerfile, and the `.dockerignore`
only within the clone
([SEC-url-sources-read-within-clone](SEC-url-sources-read-within-clone.md)). The run arguments
that G-10 also names are decided apart
([API-run-args-named-or-refused](API-run-args-named-or-refused.md)).

## Decision

We will build a Definition's Dockerfile through the engine's build API, with the classic builder,
under a tag hashed from its inputs.

1. **Subset.** `build` joins the subset of
   [API-definition-subset-grown-by-adrs §3](API-definition-subset-grown-by-adrs.md).
   - Brood must interpret its keys `dockerfile`, `context`, `args`, and `target`.
   - Brood must refuse any other key of `build` by name, such as `cacheFrom` or `options`.
   - A Definition must name exactly one of `image` and `build`.
   - Brood must refuse the older top-level `dockerFile` and `context` by name, and name
     `build.dockerfile` in the message.
2. **Paths.** `dockerfile` and `context` are relative to the folder of the `devcontainer.json`.
   Where `context` is left out, it is that folder. Brood must substitute variables in each string
   of `build`, as
   [API-definition-subset-grown-by-adrs §4](API-definition-subset-grown-by-adrs.md)
   says.
3. **Context.** Brood must send the context folder as a tar archive. It must leave out what a
   `.dockerignore` at the context's root excludes, by Docker's rules of that file. A Dockerfile
   outside the context goes into the archive under a name of Brood's own.
4. **Tag.** The image's tag is `brood-build:<hash>`, a SHA-256 over what it is built from:
   - the Dockerfile's bytes;
   - the archive's paths, modes, and contents, in order;
   - the arguments;
   - the target.

   Where the engine holds that tag, Brood must start from it and build nothing.
5. **Build.** Otherwise Brood must ask the engine to build with the classic builder, and report
   its output as a phase of `brood up`. A build that fails must end `brood up` with the builder's
   message, and Brood must write no tag. The build must get no socket of the engine (Q-1).
6. **Then.** The built image is the base image of
   [ARC-features-fetched-and-committed](ARC-features-fetched-and-committed.md) and of
   [ARC-host-ids-for-remote-user](ARC-host-ids-for-remote-user.md). Brood must put the Features
   and the host's IDs on top of it as on top of a pulled image.

**Out of scope:**

- BuildKit, and the syntax only BuildKit reads, such as `RUN --mount`;
- `cacheFrom`, `options`, and Compose;
- building again when the image a `FROM` names moved, while the inputs of clause 4 did not;
- removing the images Brood built.

## Latitude

None.

## Alternatives considered

- **The `docker build` or `podman build` CLI** — it has BuildKit, but Brood would need a CLI on
  the host's PATH and pick the right one. Brood reaches the engine through its API alone.
- **BuildKit through the API** — it reads all of the syntax, but Podman's compatible API does not
  offer it, so the same Definition would build on Docker and fail on Podman (Q-4).
- **A build on each `brood up`, on the layer cache** — simple, but each start sends the context
  and runs every step's check, which is slow for an image as large as one with the Android SDK.
- **A build only where the engine lacks the image** — a changed Dockerfile would start the old
  image until the user removes it, without a word.
- **Keep refusing `build`, and move the projects to Features** — some of the projects need system
  packages no Feature installs. They could not start in Brood.

## Sources / Prior art

- The Dev Container JSON reference, its image and Dockerfile properties:
  <https://containers.dev/implementors/json_reference/>.
- The Docker Engine API, the build of an image from a tar context:
  <https://docs.docker.com/reference/api/engine/>.
- The `.dockerignore` file: <https://docs.docker.com/build/concepts/context/#dockerignore-files>.
- Podman's Docker-compatible API, which builds with the classic builder:
  <https://docs.podman.io/en/latest/_static/api.html>.
- The `devcontainer` CLI, which builds through the `docker` CLI:
  <https://github.com/devcontainers/cli>.

## Consequences

- Positive: a project with a Dockerfile starts in Brood, on every engine of Q-4, with no CLI on
  the host.
- Positive: a Workspace whose inputs did not change starts without a build.
- Negative / trade-offs: a Dockerfile with syntax only BuildKit reads fails to build, though
  VS Code builds it.
- Negative / trade-offs: Docker deprecated the classic builder for its command line. If its API
  drops the classic builder too, this decision has to change.
- Negative / trade-offs: a base image whose tag moved is not built again until an input of
  clause 4 changes.
- Negative / trade-offs: images Brood built stay with the engine until the user removes them.
- Follow-ups: a way to build again on request; removing the images Brood built.

## Enforcement

Each of these tests cites this ADR with a `Verifies:` marker:

- The unit tests of `brood-devcontainer` in `crates/brood-devcontainer/tests/definition.rs`
  resolve `build` with its paths, its arguments, and its target. They refuse an unknown key of
  `build`, a Definition with both `image` and `build`, and the top-level `dockerFile` by name.
- The unit tests of `brood-core` in `crates/brood-core/src/build.rs` and
  `crates/brood-core/src/build/ignore.rs` build the archive by a `.dockerignore` and hash it as
  clause 4 says. They start from a tag the fake Backend holds, without a build. A unit test in
  `crates/brood-core/src/rebuild.rs` builds without the cache, moves the tag to the new image, and
  moves it back where the build fails.
- The engine tests in `crates/brood-cli/tests/workspaces.rs` run in CI. They start a Workspace
  from a Dockerfile with an argument and a target, and a second Workspace of the same inputs
  without a build. `crates/brood-cli/tests/git_sources.rs` starts a Git URL's Workspace from its
  Dockerfile.
