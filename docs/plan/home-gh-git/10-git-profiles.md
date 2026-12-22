# Ticket: git profiles in the settings, chosen at a start by the CLI and the API, and kept by the label

## What to build

The settings gain `git.profiles`, each git profile's name with its `name`, `email`, and optional
`signingKey`, and `git.default`, `host`, `none`, or a git profile's name. `brood settings` sets
`git.profiles` as the whole object in JSON; the API's `PATCH` replaces it as a whole. Each change
writes the files of each changed git profile at once: `brood/git/<name>/config` includes the host's
`system`, sets the identity and the signing key with `gpg.format`, and no `gpgSign`.

`--git <name>` and the API's `git` choose a git profile at a start or a rebuild; Brood then binds
its folder read-only at `/brood/git/profile` beside the host's snapshot, and `GIT_CONFIG_SYSTEM`
names its `config`. A git profile in use is not removed. A container whose label names a git
profile that is gone is refused, and a rebuild with a choice makes it anew. The web UI follows in
ticket 11.

## Acceptance criteria

- [ ] Given `git.profiles` with `work`, when `brood up --git work` starts a local folder or a Git
      URL, then the container binds `brood/git/work` read-only at `/brood/git/profile` and the
      snapshot at `/brood/git/host`, `GIT_CONFIG_SYSTEM` is `/brood/git/profile/config`, and the
      label `brood.git` is `work`; no other git profile is mounted
      (SEC-git-config-given-read-only §2, §8, §13).
- [ ] Given `--git`, the API's `git`, and `git.default`, when each is set, then they choose in that
      order, and a name of no git profile is refused by its name
      (SEC-git-config-given-read-only §2).
- [ ] Given a git profile's file, when it is read, then it includes `/brood/git/host/system`, sets
      `user.name` and `user.email`, and for an SSH key `user.signingKey` `key::<key>` with
      `gpg.format` `ssh`, for an OpenPGP key the key with `openpgp`, and never `commit.gpgSign` or
      `tag.gpgSign` (SEC-git-config-given-read-only §6).
- [ ] Given a container of `work`, when git runs in it, then `user.name` is the git profile's; an
      engine test decides it (SEC-git-config-given-read-only §6, §8).
- [ ] Given a change of `git.profiles` by the CLI or the API, when it lands, then the files of each
      changed git profile are written in the same change, and a removed one's folder is gone; a
      running container sees the change without a new start (SEC-git-config-given-read-only §6, §11;
      API-settings-file-with-program-keys §9).
- [ ] Given a name that breaks SEC-git-config-given-read-only §3, an empty `name` or `email`, a
      control character, or a `signingKey` that holds a private key, when it is set, then it is
      refused, the API with 400 (SEC-git-config-given-read-only §3;
      API-settings-file-with-program-keys §5).
- [ ] Given a `git.default` that names no git profile in the same change, when it is set, then it
      is refused naming both keys (API-settings-file-with-program-keys §6).
- [ ] Given a git profile that `git.default` or a container's label names, running or not, when a
      change removes it, then the CLI refuses and the API answers 409 naming the git profile and
      what names it (SEC-git-config-given-read-only §12; API-settings-file-with-program-keys §8).
- [ ] Given a container whose label names a git profile that is gone, when it starts or is rebuilt
      without a choice, then it is refused, naming `brood rebuild <name> --git <choice>`; with
      `--git host`, the rebuild makes it anew with that label (SEC-git-config-given-read-only §11).
- [ ] Given a key `git.*`, when its value names a login or `gh`, then it is refused, and no key of
      the logins names a git profile (SEC-git-config-given-read-only §4).
- [ ] Each test carries `Verifies: SEC-git-config-given-read-only` or
      `Verifies: API-settings-file-with-program-keys`; the handbook's *Settings* lists the keys.

## Read first

- Touches: the module of git's configuration that ticket 09 made,
  `crates/brood-core/src/settings.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-core/src/rebuild.rs`, `crates/brood-api/src/settings.rs`,
  `crates/brood-api/src/lib.rs`, `crates/brood-cli/src/main.rs`,
  `crates/brood-cli/tests/settings.rs`, `crates/brood-api/tests/api.rs`, `docs/HANDBOOK.md`
  (*Settings*), `docs/ARCHITECTURE.md`.
- SEC-git-config-given-read-only §2, §3, §4, §6, §8, §11, §12;
  API-settings-file-with-program-keys §2, §5, §6, §7, §8, §9.
- Glossary: *git profile* (ticket 02).
- Golden path: `logins.trusted` as a whole object in `brood settings` and the API, and
  `one_trusted_source_is_set_and_taken_off_beside_the_others` in `settings.rs`.
- Seam: unit tests of `settings.rs` and of the module of git; the CLI's and API's tests; one engine
  test.

## Blocked by

- docs/plan/home-gh-git/09-git-config-from-host.md

## Mode

with the human: it mounts git's configuration into a Workspace, whose host part may hold a token,
which OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer. Stop: when the criteria
pass, or after three failed attempts at one.
