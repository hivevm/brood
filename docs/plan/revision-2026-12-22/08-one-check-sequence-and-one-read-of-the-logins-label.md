# Ticket: both planners check a Definition by one sequence, and the label of the logins is read by one rule

## What to build

`plan_folder` and `plan_url_with` of `crates/brood-core/src/workspace.rs` each check a Definition
by the same steps: the guard of login variables, `check_env_names`, `leave_out_engine_socket`,
the logins, `refuse_unfollowed`, and `host_access::beyond`, the first two in a different order.
Each ends in its own literal of `Plan`.

The label `brood.logins` (`LOGINS_LABEL`) is read in three places by three rules:

- a rebuild (`rebuild.rs`) fails on a label it cannot read;
- a start again by folder (`plan_again` in `workspace.rs`) drops such a label without a word, and
  takes the logins as no choice was made;
- the removal of a login profile (`profiles.rs`) passes by a container whose label it cannot read,
  so a profile that container may still use can go.

The design revision of 2026-12-22 found the planners reworked: 5eddd37 had to add the host's
access to both. The three reads of the label differ today, and the removal of a profile passes
by a container whose label it cannot read; hand-off c860c85 found in its first round that "the
choice of logins outlived its repository".

One function checks a Definition for both planners. One function reads the label of the logins, and
each caller meets an unreadable label the same way.

## Acceptance criteria

- [ ] Given a container whose label `brood.logins` cannot be read, when the user starts it again by
      its folder, rebuilds it, or removes a login profile, then each refuses and names the label,
      and a test per path decides it.
- [ ] Given a Definition that each check refuses, when it is started from a local folder, a clone in
      the volume, and a clone in a host folder, then each source refuses it with the same message.
- [ ] Given the change, when `workspace.rs` is read, then the steps of the check stand once.

## Read first

- Touches: `crates/brood-core/src/workspace.rs` (`plan_folder`, `plan_url_with`, `plan_again`),
  `crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/profiles.rs`,
  `crates/brood-core/src/claude.rs`, `crates/brood-cli/tests/workspaces.rs`
- `docs/adr/SEC-logins-sourced-per-program.md`, `docs/adr/SEC-host-access-asked-each-start.md`,
  `docs/adr/SEC-engine-socket-kept-out.md`
- `docs/CONVENTIONS.md`: "A start option or refusal has a test per source"

## Blocked by

- docs/plan/revision-2026-12-22/07-a-rebuild-is-its-own-path.md (both reshape the planners)

## Mode

with the human: the refusal of an unreadable label is new behaviour of a start.
