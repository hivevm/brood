# Ticket: a Workspace gets the host's `hosts.yml` of `gh` alone, writable, and keeps its own `config.yml`

## What to build

Where a Workspace gets `gh`'s login, Brood binds the host's `hosts.yml` alone, writable, at
`hosts.yml` in the target folder, and neither `gh`'s folder nor its `config.yml`. `gh` writes
`hosts.yml` in place, so the file keeps its inode, and a sign-in, renewal, switch, or logout in a
Workspace or on the host reaches every place. The engine makes the target folder, and each missing
folder above it, as root. Before any process of the user runs, Brood gives each of them to the
Workspace's remote user, so that `gh` writes its own `config.yml` there at the first
`gh auth login`. Brood never changes the owner of `hosts.yml`. Where the host
has no `hosts.yml`, Brood creates it first, empty, with the mode `0600`, in a folder of the mode
`0700`.

A test pins that `gh` writes in place: where a later `gh` writes by a rename, it fails, and the ADR
has to be revisited.

## Acceptance criteria

- [ ] Given `gh`'s login given, when the container is created, then its mounts hold a writable bind
      of the host's `hosts.yml` at `<target>/hosts.yml`, and none of `gh`'s folder or `config.yml`
      (SEC-logins-given-from-host §3).
- [ ] Given no `hosts.yml` on the host, when `brood up` runs, then Brood creates it, empty, with the
      mode `0600`, and its folder with `0700`, before any call that creates the container
      (SEC-logins-given-from-host §3).
- [ ] Given a new container with `/brood/gh`, when the first process of the user runs, then
      `/brood/gh` and each folder above it that the engine made, `/brood` among them, belong to
      the remote user, and the user's write of a file there succeeds
      (SEC-logins-given-from-host §3).
- [ ] Given that container, when the owner of `hosts.yml` is read, on the host and in the
      container, then it is as before the start (SEC-logins-given-from-host §3).
- [ ] Given `GH_CONFIG_DIR` in the Definition's `containerEnv`, or a Definition's mount of the
      host's `gh` folder, when it starts, then the target follows them as
      SEC-logins-given-from-host §3 says, and the Definition's mount is left out and named in
      `logins-replaced` (SEC-logins-given-from-host §3, §8).
- [ ] Given a stand-in `hosts.yml`, when `gh auth switch` runs on it, then its inode stays; the
      test `gh_writes_its_hosts_file_in_place_so_a_bind_of_it_stays_shared` in a new
      `crates/brood-cli/tests/gh.rs` decides it (SEC-logins-given-from-host §9, *Enforcement*).
- [ ] Given a running Workspace, when the host's `hosts.yml` is written in place, then the
      Workspace reads the new content; an engine test decides it (SEC-logins-given-from-host §9).
- [ ] Given `gh`'s login withheld, when it starts, then no mount and no variable of `gh` is added,
      and no host file or folder created (SEC-logins-given-from-host §4).
- [ ] The tests carry `Verifies: SEC-logins-given-from-host`; the handbook's *`gh` in a Workspace*
      says that aliases and `gh config` live in each Workspace's own `config.yml`.

## Read first

- Touches: `crates/brood-core/src/claude.rs` (`apply`, `login_mount`, `create_missing`),
  `crates/brood-core/src/workspace.rs`, `crates/brood-cli/tests/claude.rs`, a new
  `crates/brood-cli/tests/gh.rs`, `docs/HANDBOOK.md` (*`gh` in a Workspace*), `docs/ARCHITECTURE.md`
  (step 3 of `brood up <folder>`).
- SEC-logins-given-from-host §1, §3, §4, §9, §10, and *Consequences* on `config.yml`.
- The owner of the folders is changed in the container, as root, before any process of the
  user runs, such as in the steps after the start (`crates/brood-api/src/after_start.rs`), before
  the lifecycle commands. The session names the way it chose in the hand-off.
- SEC-home-mounted-by-named-folders §4: Brood's mount of `hosts.yml` alone passes; where ticket 04
  has landed, a container with this mount starts again.
- Glossary: *Login*, *Workspace*.
- Golden path: `a_missing_folder_is_made_for_the_user_alone_and_an_existing_one_keeps_its_mode` in
  `claude.rs`; `gh_comes_from_the_hosts_copy_without_its_login_and_its_login_without_gh` in
  `crates/brood-cli/tests/claude.rs` for an engine test of `gh`.
- Conventions: *A slip only an engine shows costs a round of CI*.
- Seam: unit tests of the mounts in `claude.rs`; engine tests in `crates/brood-cli/tests/`, which
  run in CI.

## Blocked by

- docs/plan/home-gh-git/05-logins-without-profiles.md

## Mode

with the human: it is a mount of credentials into a Workspace
(OPS-agents-work-tickets-in-parallel §6). Stop: when the criteria pass, or after three failed
attempts at one, or where `gh` turns out to write by a rename; then the ADR is revisited with the
maintainer before anything else.
