# Spec: Dockerfile builds and run arguments

## Problem

Nine of the maintainer's sixteen projects with a Dev Container do not start in Brood. `brood up`
refuses them by name, as G-13 asks:

- four build their image from a Dockerfile, with `build`;
- six pass arguments of `docker run`, with `runArgs`: an extra host to reach the host, the host's
  network, a limit of processes, a hostname, or a tmpfs with a mode;
- one mounts a tmpfs with the option `tmpfs-mode`;
- one runs a `postAttachCommand`, which stays refused.

Their users start them in VS Code instead, and lose what Brood gives: Sessions that outlive the
client, the daemon's forwards, and Claude Code in each Workspace.

## Solution

`brood up` starts a definition that builds its image from a Dockerfile. It sends the context
through the engine's API, builds once, and starts later Workspaces from the same image while
nothing it is built from changed. Features go on top of the built image, as on top of a pulled
one.

`brood up` applies five run arguments: `--add-host`, `--network host`, `--pids-limit`,
`--hostname`, and `--tmpfs`. It names a Workspace on the host's network in a phase of its own. It
reads `tmpfs-mode` and `tmpfs-size` on a tmpfs mount. Every other run argument stays refused by
name.

## Existing behaviour

- `brood up` refuses `build`, `runArgs`, and an unknown mount option by name, before any call to
  the engine. The tests of `brood-devcontainer` pin the refusal of unknown properties; the change
  keeps it for every key and flag outside the new lists.
- A definition names `image`; Brood pulls it, derives an image with Features and the host's IDs
  where asked, and creates the container through the Backend. The engine tests of Features in
  `brood-cli`, and the fake Backend's tests in `brood-core`, pin that path; it must stay as it is
  for a definition with `image`.
- Forwards already skip found ports of a Workspace on the host's network.
- No existing data moves: a definition that started before starts the same way.

## Goals served

- G-3, G-11: `brood up` of a local folder, with or without NUC.
- G-13: what stays outside the subset is still refused by name.
- G-23, new in this plan: a Dockerfile and the listed run arguments.
- Q-1: no build and no run argument gives a Workspace the engine's socket.
- Q-4: the build runs on Docker and Podman alike.

## User stories

1. As a developer whose project builds its image from a Dockerfile, I want `brood up` to build it,
   so that I start the project in Brood as in VS Code.
2. As that developer, I want a second `brood up` to start at once while the Dockerfile and its
   context did not change, so that I do not wait minutes for the same image.
3. As that developer, I want a changed Dockerfile or context to be built again, so that I never
   start an image older than my definition.
4. As that developer, I want build arguments and a target stage to reach the build, so that one
   Dockerfile serves several images.
5. As a developer, I want the `.dockerignore` of my context respected, so that build output and
   secrets do not go to the engine.
6. As a developer whose project reaches the host as `host.docker.internal`, I want
   `--add-host` with `host-gateway` applied, so that my tools find the host.
7. As a developer whose project needs the host's network, I want `--network host` applied and
   named, so that it works and I see what the Workspace shares.
8. As a developer, I want `--pids-limit`, `--hostname`, and `--tmpfs` applied as `docker run`
   applies them.
9. As a developer, I want a tmpfs mount's `tmpfs-mode` read, so that `/tmp` has the mode my tools
   expect.
10. As a developer, I want any other run argument refused by name, so that I learn at once what
    Brood does not do.
11. As a user of the UI, I want the build's progress and the host network's notice in the start's
    phases, as `brood up` shows them.

## Implementation decisions

- The maintainer chose on 2026-12-07:
  - the build through the engine's API, with the classic builder;
  - a tag by the hash of the build's inputs;
  - `--network host` allowed and named;
  - a new criterion G-23.
- `brood-devcontainer` reads `build` and `runArgs` into the resolved Definition. Its base is
  either an image to pull or a build; neither is both.
- The Backend gains one operation: build an image from a tar archive, with a Dockerfile's path, the
  arguments, and a target, under a tag, its output as progress. The fake Backend records it.
- `brood-core` makes the archive by the `.dockerignore`, hashes it with the other inputs, and
  builds only where the engine lacks the tag. Features and the host's IDs derive from the built
  image as from a pulled one.
- The container's specification of the Backend gains the extra hosts, the network mode, the limit
  of processes, the hostname, and the tmpfs mounts with their options.
- `brood up` and the API's start show the build as a phase, and the host network as a phase.
- The README and the architecture overview name the new properties.

## Testing decisions

- Unit tests of `brood-devcontainer` for each property, flag, and refusal, as the tests of
  `mounts` and `features` do.
- Unit tests of `brood-core` with the fake Backend for the archive, the hash, a start from a held
  tag, and the container's fields, as the tests of Features' derivation do.
- Engine tests in `brood-cli`, run in CI, as the Feature tests of its `workspaces` tests do: a
  Workspace from a Dockerfile with an argument and a target, started twice; a Workspace with the
  run arguments, read inside.

## Out of scope

- BuildKit and its syntax, `cacheFrom`, `options`, and Compose.
- Building again on request, and removing the images Brood built.
- `postAttachCommand`, which the subset ADR refuses.
- Flags of `docker run` outside the list, and networks other than the host's.
- Changes to the maintainer's other projects, such as moving one to Features.

## ADR impact

- Bound by API-devcontainer-json-subset-with-features, ARC-features-fetched-and-committed,
  ARC-host-ids-under-every-engine, ARC-backends-start-containers, SEC-lifecycle-and-host-commands,
  ARC-start-steps-in-one-place, and API-forwards-held-by-daemon §5. Of the `NUC-` ADRs,
  NUC-large-work-is-planned and NUC-decisions-cite-tests.
- Two new proposed ADRs in this plan, accepted before the tickets start:
  - ARC-images-built-from-dockerfile, for the build;
  - API-run-args-from-named-list, for the run arguments and the tmpfs options.
- Both add to the subset as API-forwards-held-by-daemon §1 did, without superseding the subset
  ADR.
