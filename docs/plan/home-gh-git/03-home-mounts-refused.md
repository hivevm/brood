# Ticket: a Definition's mount into the home is refused by name, before the engine, for every source and every choice of logins

## What to build

The tracer bullet of SEC-home-mounted-by-named-folders. A new container of `brood up`,
`brood rebuild`, or the API's start or rebuild is refused before any call to the engine where its
Definition's `mounts` or `workspaceMount` bind a host path in the home, or one that holds the
home. Only the Workspace folder, a mount in it, and Brood's own mounts pass. The refusal names the
Definition, the mount's source and target, the reason, and what to do. Brood's own folders are
refused as mounts and as a Workspace folder, wherever they lie.

The data folder of Claude Code has no setting before ticket 12. Here it is its default, which lies
in the folder `brood` of the data; ticket 12 adds the folder that `claude.dataFolder` names.

The status line of SEC-home-mounted-by-named-folders flips with this ticket's tests, where the
maintainer did not flip it in ticket 02.

## Acceptance criteria

- [ ] Given a Definition that binds `~`, `/home`, `/var/home`, `/`, `~/bin`, `~/.local`, `~/.ssh`,
      or `~/.m2`, when a local folder, a clone in the volume, or a clone in a host folder starts
      under `host`, `none`, or one program's login, then each is refused before any call to the
      engine (SEC-home-mounted-by-named-folders §1, §6).
- [ ] Given such a source in `workspaceMount`, or a volume whose source is an absolute path in the
      home, when it starts, then it is refused (SEC-home-mounted-by-named-folders §1).
- [ ] Given a mount of `~/.gitconfig` or `~/.config/git`, read-only or writable, when it starts,
      then it is refused (SEC-home-mounted-by-named-folders §1).
- [ ] Given a source with `..`, or a symbolic link `x` in the Workspace folder that leads to
      `~/.gitconfig`, mounted as `${localWorkspaceFolder}/x`, when it starts, then it is refused
      (SEC-home-mounted-by-named-folders §2).
- [ ] Given a source that is no absolute path, or any bind from the host while `HOME` is unset or
      empty, when it starts, then it is refused with that reason
      (SEC-home-mounted-by-named-folders §2, §8).
- [ ] Given the Workspace folder and a mount below it, when it starts, then both pass, and so does
      each of Brood's own mounts that exists today: the login folders and the display's cookie
      (SEC-home-mounted-by-named-folders §3, §4).
- [ ] Given `brood up ~`, a Workspace folder that holds the home, or one in or around a folder
      `brood` of configuration, cache, data, or state, or the host's folder of Claude Code or `gh`,
      when it starts, then it is refused (SEC-home-mounted-by-named-folders §3).
- [ ] Given a Definition that mounts a folder `brood` of the host user's, one in it, or one that
      holds it, or a source of Brood's own mounts, when it starts, then it is refused
      (SEC-home-mounted-by-named-folders §4).
- [ ] Given a mount that a logins ADR leaves out and names, when it starts, then it is not refused
      here (SEC-home-mounted-by-named-folders §4, last item).
- [ ] Given any refusal of this ticket, when the API answers a start or a rebuild, then the answer
      carries the message and no field `logins` (SEC-home-mounted-by-named-folders §8).
- [ ] Given `--allow-host-path` or a trusted source, when such a mount starts, then it is still
      refused (SEC-home-mounted-by-named-folders §6).
- [ ] Given the comment on `refuse_copy` that lets a mount of the home pass, when this lands, then
      it states the new rule (*Follow-ups*).
- [ ] Each test carries `Verifies: SEC-home-mounted-by-named-folders`, and the handbook names the
      refusal and what to do.

## Read first

- Touches: `crates/brood-core/src/claude.rs` (`refuse_copy`, `refuse_ways`),
  `crates/brood-core/src/workspace.rs` (`Checking`), `crates/brood-core/src/rebuild.rs`,
  `crates/brood-core/src/display.rs` (`state_dir`), `crates/brood-core/src/host_access.rs`,
  `crates/brood-api/src/lib.rs` (the refusal's answer), `docs/HANDBOOK.md` (*Paths and variables of
  the host*), `docs/ARCHITECTURE.md` (*How it runs*, `brood up <folder>` step 1).
- SEC-home-mounted-by-named-folders whole; SEC-logins-given-from-host §4 for the comparison of
  paths; SEC-host-access-asked-each-start §5.
- Glossary: *Definition*, *Workspace*, *Login*.
- Conventions: *A start option or refusal has a test per source*.
- Golden path: `a_folder_that_holds_the_engines_socket_is_refused_for_every_source` and
  `each_source_refuses_a_definition_with_the_same_message` in `workspace.rs`;
  `a_link_to_a_host_folder_counts_as_the_folder` in `claude.rs`.
- Seam: unit tests of `brood-core` over the fake Backend, with the closure of host variables; one
  test of `crates/brood-api/tests/api.rs` for the answer.

## Blocked by

- docs/plan/home-gh-git/02-accept-the-five-adrs.md

## Mode

with the human: it decides which mounts reach a Workspace, among them the mounts of credentials,
which OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer. Stop: when the criteria
pass, or after three failed attempts at one criterion, or where the existing tests of the logins
need a change of what they check; the session then hands off with the open criterion.
