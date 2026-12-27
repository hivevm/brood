# API-workspace-rebuilt-from-its-definition: Brood rebuilds a Workspace from its Definition, and takes the old container away only once the new one can be created

- **Status:** 🟢 accepted
- **Date:** 2026-12-20
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, the command `brood rebuild`, the Workspace endpoints of the API, the Workspace's menu in the web UI

## Context

A change of a Definition, its Dockerfile, or its Features reaches a Workspace only in a new
container. G-15 asks for a rebuild that replaces the container, keeps the source and the choices
of the start, and leaves the old container where the Definition is refused or the build fails.
Without it, the user runs `brood rm` and `brood up`, and has to know the options of the first
start. The maintainer asked for it in the web UI's menu on 2026-12-20, as *Rebuild Container* of
VS Code.

Forces:

- **A removal first loses the container.** A Definition that Brood refuses, or a build that fails,
  leaves the user without one.
- **An image is reused by its inputs.** A tag hashed from them names each built image
  ([ARC-images-built-from-dockerfile §4](ARC-images-built-from-dockerfile.md)) and each image with
  Features ([ARC-features-fetched-and-committed §5](ARC-features-fetched-and-committed.md)). Where
  the engine holds the tag, Brood builds nothing. So `apt-get install` in an unchanged Dockerfile
  never brings a newer package.
- **What was chosen is recorded in part.** The container's labels name its logins and its display
  ([ARC-record-labels-in-one-module](ARC-record-labels-in-one-module.md)). They do not name what a
  Git URL was allowed on the host.
- **Sessions end with the container.** `brood rm` asks first where Sessions run
  ([API-workspace-stop-keeps-container §6](API-workspace-stop-keeps-container.md)).

On 2026-12-20 the maintainer chose to use the cache, and to offer a build without it on request.

## Decision

We will rebuild a Workspace in one step that replaces its container and keeps its source.

1. **Command.** `brood rebuild <name>` creates the Workspace's container anew from its source. `POST
   /api/v1/workspaces/{name}/rebuild` does the same and answers as the API's start does. The web UI
   must offer it in the Workspace's menu.
2. **Kept.** The folder or the clone, the volumes, the name, and the current Workspace stay. Brood
   must not fetch into a clone.
3. **Asking.** The web UI must ask before each rebuild. It must say that Sessions end, and that what
   was installed by hand in the container goes. As for a stop, the command and the API follow
   [API-workspace-stop-keeps-container §3](API-workspace-stop-keeps-container.md) to clause 5 there,
   with `--force` and `?force=true`.
4. **Order.** Brood must first read the Definition, make each check of a start, and pull or build
   the image. Only then it must remove the old container and create the new one. Where an earlier
   step fails, the old container must stay as it was.
5. **Choices.** The new container gets the logins and the display that the labels of the old one
   name. An option of the call wins over them. The checks of a start hold all the same, such as
   those on a Git URL's clone.
6. **No permission carried over.** What a Git URL was allowed on the host must be given again, by
   the same options as at a start. Without them, Brood must refuse before clause 4 removes anything.
7. **Cache.** A rebuild reuses each image a start would reuse.
8. **Without the cache.** `--no-cache`, `"noCache": true`, and a checkbox in the web UI's question
   ask for a full build.
   - Brood must pull the base image anew. It must ask the engine to build without its layer cache,
     and install the Features anew.
   - Before that, Brood must move the two tags of the Definition's images to names under
     `brood-replaced`. So the engine holds the tags no longer, and the rules of a start build anew.
   - Where a build fails, Brood must move the tags back.
   - Brood must remove a name under `brood-replaced` once the rebuild ended.
   - Brood must not remove an image by force, since Podman then removes the containers that use it.

**Out of scope:**

- a rebuild that starts by itself when a Definition changes, and a hint that it changed;
- removing images that no container uses;
- fetching new commits into a clone;
- a container that Brood did not start.

## Latitude

None.

## Alternatives considered

- **`brood rm` and `brood up` by the user** — it needs nothing new. The user loses the container
  where the new one is refused, and has to know each option of the first start.
- **An option `brood up --rebuild`** — no new command. But `brood up` takes a source, while a
  rebuild concerns a Workspace that has a name.
- **Always without the cache** — it is never stale. Each change of one line then costs minutes.
- **Never without the cache** — the maintainer wants a way to newer packages.
- **A new tag for each full build** — no tag moves. But the next start would look for the hashed tag
  and find the old image.
- **Keep the old container under another name until the new one runs** — a failed create would lose
  nothing either. Two containers of one Workspace would carry its labels, and its ports would meet.
- **Record the permissions in a label too** — fewer options at a rebuild. An agent may have changed
  the Definition since, and the old permission would cover what nobody read.

## Sources / Prior art

- Visual Studio Code, *Rebuild Container* and *Rebuild Without Cache*, the two commands as known;
  the page was not opened again for this record —
  <https://code.visualstudio.com/docs/devcontainers/containers>.
- The Docker Engine API, the parameters `nocache` and `pull` of a build, and the tag of an image, as
  known — <https://docs.docker.com/reference/api/engine/>.
- `podman-rmi(1)`, where `--force` removes the containers that use the image, as known —
  <https://docs.podman.io/en/latest/markdown/podman-rmi.1.html>.

## Consequences

- Positive: a changed Definition is one click away, and a refused one costs nothing.
- Positive: the user gets newer packages without a change of the Dockerfile.
- Negative / trade-offs: between the removal and the new container, a fault of the engine leaves
  none. The next start creates it.
- Negative / trade-offs: the Workspace runs on during the build, so a rebuild needs the disk space
  of both images.
- Negative / trade-offs: after a full build, the next new Workspace of the same Definition starts
  from the new image, while a running one keeps the old.
- Follow-ups: a hint that a Workspace's Definition changed since its container was made.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- Unit tests of `brood-core` in `crates/brood-core/src/rebuild.rs` run with the fake Backend:
  - `a_refused_definition_and_a_failed_build_leave_the_old_container`,
    `what_the_engine_takes_no_container_for_leaves_the_old_one`, and
    `a_git_urls_clone_in_a_folder_needs_its_permissions_again` check the order of clause 4 and
    clause 6;
  - `the_logins_carry_over_and_an_option_wins`,
    `a_rebuild_without_options_keeps_each_choice_of_the_old_container`, and
    `the_display_carries_over_and_its_lack_is_named` check clause 5;
  - `a_build_without_the_cache_moves_the_tag_and_a_failed_one_moves_it_back` and
    `an_image_is_pulled_again_only_without_the_cache` check clause 8.
- Unit tests in `crates/brood-core/src/workspace.rs` and `crates/brood-core/src/labels.rs` check
  the order of the engine's calls and the display an old container's labels name.
- `a_rebuild_refuses_while_sessions_run_and_streams_its_steps`, in
  `crates/brood-api/tests/api.rs`, checks the answer `409` where Sessions run.
- `the_menu_rebuilds_a_workspace_after_a_question_and_says_why_it_could_not`, in
  `crates/brood-api/tests/page/mod.rs`, checks the web UI's question in a headless browser.
- `a_rebuild_replaces_the_container_with_the_cache_and_without`, in
  `crates/brood-cli/tests/workspaces.rs`, rebuilds a Workspace with a Dockerfile on each engine of
  Q-4, with the cache and without, and checks that a file of the source stays.
  `a_clone_in_a_host_folder_stays_a_git_urls_through_a_rebuild`, in
  `crates/brood-cli/tests/git_sources.rs`, rebuilds a clone in a host folder.
