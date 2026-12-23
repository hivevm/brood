# Ticket: git's configuration reaches each container user from a volume of the Workspace's own

## What to build

SEC-git-config-in-a-volume, once accepted. A new Workspace whose choice of git is not `none` gets
the volume `brood-git-<name>`, which Brood writes before each start and mounts read-only at
`/brood/git`. A container user of any UID reads it, and a Workspace without other host binds keeps
SELinux's separation.

- Before the container starts, at its creation, its rebuild, and each start while stopped, Brood
  writes the volume anew through the engine: `host/` with the copies of the host's files and
  `system`, and `profile/config` for a git profile. Folders have the mode `0755`, files `0644`.
- The volume carries the label `brood.source`. One of that name without the label is refused.
- `GIT_CONFIG_SYSTEM` names the same paths as today, so git's levels and the helper of `gh` stay.
- `brood rm` and the API's removal remove the labelled volume after the container, without asking.
  A rebuild to `none` removes it.
- A container from before, with a bind under `brood/git`, starts as today, and Brood writes its
  host copy before each start. A rebuild moves it to the volume. No new container gets a folder
  under `brood/git`.
- A change of a git profile reaches a Workspace at its next start; the web UI's settings of git
  say so.

## Acceptance criteria

- [ ] Given a new Workspace with `host` or a git profile, when it is created, then it has the
      volume `brood-git-<name>` with the label `brood.source`, mounted read-only at `/brood/git`,
      and no bind under `brood/git`; with `none`, no volume (SEC-git-config-in-a-volume §5, §9).
- [ ] Given a volume `brood-git-<name>` without the label, when the Workspace starts, then
      `brood up` refuses before the engine creates anything, naming the volume
      (SEC-git-config-in-a-volume §5).
- [ ] Given the host's files and a git profile, when the volume is written, then it holds the
      copies of clause 1 that exist, `system`, and `profile/config` for the profile, each folder
      `0755` and each file `0644`, and nothing of a file the host removed
      (SEC-git-config-in-a-volume §6, §7, §8).
- [ ] Given a stopped Workspace whose git profile changed, when it starts again, then git in it
      reads the new identity; a running Workspace keeps the old one until then
      (SEC-git-config-in-a-volume §6, §12).
- [ ] Given a container whose remote user has another UID than the host's user, when git runs in
      it as that user, then it reads the host's `user.name` with `host`, a git profile's name wins
      over the host's with that profile, and a write into `/brood/git` fails; an engine test in
      `crates/brood-cli/tests/` decides it (SEC-git-config-in-a-volume §7, §8, §16).
- [ ] Given a write of the volume that fails, when the Workspace starts, then the start fails,
      naming the volume and the cause, and no copy's content (SEC-git-config-in-a-volume §8).
- [ ] Given a Workspace with its volume, when it is rebuilt with `--git none`, then the volume is
      removed after the old container (SEC-git-config-in-a-volume §13).
- [ ] Given an engine that reports SELinux, when a Git URL's Workspace in the volume with `host` is
      created, then its container gets no `label=disable` and no phase `selinux-off`
      (SEC-git-config-in-a-volume §9).
- [ ] Given a Workspace with its volume, when `brood rm` or the API's removal removes it, then the
      volume goes after the container, without a question; a volume of that name without the label
      stays (SEC-git-config-in-a-volume §14).
- [ ] Given a container created with a bind of `brood/git/host`, when it starts, then Brood writes
      the host copy with the modes `0700` and `0600` and starts it; when it is rebuilt, then the
      new container has the volume (SEC-git-config-in-a-volume §17).
- [ ] Given the web UI's settings, when the section of git shows, then it says that a change
      reaches a Workspace at its next start (SEC-git-config-in-a-volume §18).
- [ ] Each test that cites SEC-git-config-given-read-only for a rule this ADR keeps carries
      `Verifies: SEC-git-config-in-a-volume`; the tests of the bind's modes and of the live update
      of a running Workspace are rewritten for the volume, each with its reason in the hand-off.
- [ ] `docs/HANDBOOK.md`, `docs/ARCHITECTURE.md`, and `docs/API.md` name the volume in place of
      the folder `brood/git`.

## Read first

- Touches: `crates/brood-core/src/git_config.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/home.rs`,
  `crates/brood-core/src/lib.rs` (`Backend`), `crates/brood-core/src/docker.rs`,
  `crates/brood-core/src/fake.rs`, `crates/brood-api/src/lib.rs` (the removal, the page),
  `crates/brood-cli/src/main.rs` (`rm`), `crates/brood-cli/tests/claude.rs`,
  `crates/brood-api/tests/page/mod.rs`, `docs/HANDBOOK.md`, `docs/ARCHITECTURE.md`, `docs/API.md`.
- SEC-git-config-in-a-volume whole; SEC-selinux-off-and-no-relabel §1, §2, §3;
  OPS-claude-data-kept-per-workspace §3, §8, §10.
- Golden path: the volume `brood-claude-<name>`: `volume_of`, `volume_labels`, `has_own_volume`,
  and `remove_own_volume` in `crates/brood-core/src/claude_data.rs`; the helper that reads a
  volume clone's Definition (ARC-git-urls-cloned-by-helper §5); `Backend::upload`.
- Conventions: *A slip only an engine shows costs a round of CI*.
- Seam: unit tests of `brood-core` over the fake Backend; an engine test of `brood-cli` with a
  remote user of another UID.

## Blocked by

- docs/plan/revision-2026-12-23/11-accept-the-git-configuration-in-a-volume.md

## Mode

with the human: the host's git configuration may hold a token, and the volume makes it readable to
each user of the container, so this is a mount of credentials
(OPS-agents-work-tickets-in-parallel §6). Stop: when the criteria pass, or after three failed
attempts at one, or where an engine does not take the write of the volume as the ADR's Latitude
expects.
