# Ticket: a new Workspace gets the host's git configuration, read-only at git's system level, and `gh` as git's helper for GitHub

## What to build

The tracer of SEC-git-config-given-read-only, with the choices `host` and `none`; git profiles
follow in ticket 10.

- Before each start of a container whose choice is `host`, Brood writes the snapshot
  `brood/git/host` under the host user's configuration: a copy of each of git's global files that
  the host has, and a file `system` that includes the image's `/etc/gitconfig`, names the copies of
  `ignore` and `attributes`, and includes the copies of `config` and `gitconfig`. It never reads
  `credentials` or `~/.git-credentials`.
- It binds the snapshot read-only at `/brood/git/host`, and sets `GIT_CONFIG_SYSTEM` to its
  `system`. It sets no `GIT_CONFIG_GLOBAL`, so `git config --global` writes the container's own
  file, and wins.
- `brood up --git host|none`, `brood rebuild --git`, and the API's field `git` choose; without
  one, `host`. The label `brood.git` names the choice, and a rebuild keeps it.
- Where the Workspace gets `gh`'s login, the environment sets `gh` as git's only credential helper
  for `https://github.com` and `https://gist.github.com`, for each choice of git.

The maintainer accepted SEC-git-config-given-read-only on 2026-12-22. Its status line flips with
this ticket's tests.

## Acceptance criteria

- [ ] Given a local folder and a Git URL without a choice, when each starts, then it gets `host`,
      and the label `brood.git` says so (SEC-git-config-given-read-only §2, §11).
- [ ] Given a host with `~/.config/git/config`, `~/.gitconfig`, `ignore`, `attributes`, and
      `credentials`, when a container starts, then the snapshot holds copies of the four, never
      `credentials`, and a file the host removed is gone from it
      (SEC-git-config-given-read-only §1, §5).
- [ ] Given the snapshot, when `system` is read, then it includes `/etc/gitconfig`, names the copies
      of `ignore` and `attributes`, then includes `config`, then `gitconfig`
      (SEC-git-config-given-read-only §5).
- [ ] Given the snapshot, when it is written, then each folder has the mode `0700` and each file
      `0600`, a reader sees the old file or the new one whole, and no copy's content is printed,
      logged, or sent through the API (SEC-git-config-given-read-only §7).
- [ ] Given `host`, when the container is created, then it has one read-only bind of the snapshot
      at `/brood/git/host`, `GIT_CONFIG_SYSTEM` names its `system`, and no `GIT_CONFIG_GLOBAL` is
      set; `none` adds no mount and no variable of git (SEC-git-config-given-read-only §8).
- [ ] Given a container with `host`, when git runs in it, then it reads the host's `user.name` at
      the system level, `git config --global user.name x` writes and wins, a write into `/brood/git`
      fails, and the host's files are unchanged; an engine test decides it
      (SEC-git-config-given-read-only §8, §13).
- [ ] Given a Definition whose `containerEnv` or `remoteEnv` sets `GIT_CONFIG_SYSTEM` or
      `GIT_CONFIG_NOSYSTEM`, or a mount at, in, or around `/brood/git`, when it starts with `host`,
      then it is refused before the engine, naming the cause and `--git none`; with `none`, it
      starts (SEC-git-config-given-read-only §9).
- [ ] Given `gh`'s login, when the container is created, then its environment holds the four pairs
      of clause 10 and `GIT_CONFIG_COUNT=4`, for `host` and for `none`; without the login, none of
      them; a Definition that sets one of them is refused where Brood sets them
      (SEC-git-config-given-read-only §10).
- [ ] Given a host helper such as `osxkeychain` in the snapshot, when `git credential fill` runs for
      `github.com` in the container, then only `gh` is called; an engine test decides it
      (SEC-git-config-given-read-only §10).
- [ ] Given a container with `brood.git` `host`, when it is rebuilt without a choice, then the new
      one has `host`; with `--git none`, `none`; a container without the label gets `host`
      (SEC-git-config-given-read-only §2).
- [ ] Given an existing container, when it starts with another `--git`, then nothing changes and
      the phase `not-applied` names the choice; a label `brood.git` that is no choice is refused by
      name with `brood rm <name>` (SEC-git-config-given-read-only §11).
- [ ] Given SEC-home-mounted-by-named-folders §4, when a container with this mount starts again,
      then it starts.
- [ ] Each test carries `Verifies: SEC-git-config-given-read-only`; the handbook gets a section on
      git in a Workspace.

## Read first

- Touches: a new module of `crates/brood-core/src/` for git's configuration,
  `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/rebuild.rs`,
  `crates/brood-core/src/home.rs` (`Held`, whose list of Brood's own mounts takes the snapshot's),
  `crates/brood-core/src/lib.rs`, `crates/brood-api/src/lib.rs`, `crates/brood-cli/src/main.rs`,
  `crates/brood-cli/tests/` (an engine test), `crates/brood-api/tests/api.rs`, `docs/HANDBOOK.md`
  (*Agentic work*), `docs/ARCHITECTURE.md` (the modules of `brood-core`, step 3 of `brood up
  <folder>`, the labels), `docs/API.md`.
- SEC-git-config-given-read-only whole; SEC-logins-given-from-host §3, §4, §5 for the label and the
  rebuild it mirrors; ARC-workspaces-recorded-as-container-labels.
- Glossary: *Workspace*, *Login*; the *git profile* entry of ticket 02.
- Golden path: the label `brood.logins` and `the_logins_carry_over_and_an_option_wins` in
  `rebuild.rs`; the writes by rename with a lock in `crates/brood-core/src/settings.rs`.
- Conventions: *A start option or refusal has a test per source*; *A slip only an engine shows
  costs a round of CI*.
- Seam: unit tests of `brood-core` over the fake Backend with a stand-in home; an engine test of
  `brood-cli` for git's levels and the helper.

## Blocked by

- docs/plan/home-gh-git/02-accept-the-five-adrs.md

## Mode

with the human: the host's git configuration may hold a token, and the helper hands `gh`'s token to
git, so this is a mount of credentials (OPS-agents-work-tickets-in-parallel §6). Stop: when the
criteria pass, or after three failed attempts at one, or where git in the CI's images reads the
levels otherwise than the ADR's trials found.
