# Ticket: decide whether one ADR states what a Workspace gets of the host

## What to build

The work since 2026-12-22 added or superseded a decision on each thing of the host a Workspace may
reach. In force today, each true on its own:

- SEC-home-mounted-by-named-folders: a Definition reaches the home only through the Workspace
  folder and the logins;
- SEC-logins-given-from-host: each program's login is the host's or none;
- SEC-git-config-given-read-only: git's configuration, read-only;
- OPS-claude-data-kept-per-workspace: Claude Code's data in a folder of its own;
- OPS-programs-brought-from-host-copies: Claude Code and `gh` from verified copies;
- SEC-engine-socket-kept-out, SEC-host-access-asked-each-start, SEC-host-display-for-workspace,
  SEC-host-ports-refuse-the-engine, and SEC-selinux-off-and-no-relabel beside them.

Said in one sentence, the set is the maintainer's principle of 2026-12-23: a Workspace gets nothing
of the host unless Brood brings it by name or the user allows it. Each of them lists its part of
Brood's own mounts again. Their texts drifted apart as the system moved:

- SEC-home-mounted-by-named-folders §4 still lets pass "the subfolder `config` of the Workspace's
  data folder" where the login is withheld. Brood keeps that data in the volume
  `brood-claude-<name>` since #113, and binds no such folder. It still calls three accepted
  siblings "proposed" (hand-off of #113, d15275ad, *Unsure*).
- SEC-selinux-off-and-no-relabel §2 lists the binds it counts without the copy of git's
  configuration (hand-off of release 0.9.0, 3acf7ab6). It names the places of a Workspace's
  folder of Claude Code's data nowhere either: its "shared logins" covers the host's base at most.
- API-workspace-rebuilt-from-its-definition §5 names the logins and the display as what a rebuild
  carries over. Git's choice and Claude Code's data carry over too, by their own ADRs (ticket 01 of
  this revision).

An accepted ADR changes only by a superseding one or by a normalization
(NUC-decisions-are-proposed-then-accepted §6). The human decides one of these:

- a consolidating ADR, proposed through `propose-adr`, that supersedes the set
  (NUC-adrs-are-named-by-category §4);
- superseding ADRs for the three texts alone;
- the next normalization, which restates them, with the drift kept in this ticket until then.

## The human's decision

On 2026-12-23 the human chose one consolidating ADR, proposed through `propose-adr` once ticket 06
is decided: it states in one decision what a Workspace gets of the host, the maintainer's principle
that a Workspace gets nothing of it unless Brood brings it by name or the user allows it, and
supersedes the set above. Superseding ADRs for the three texts alone, and waiting for the next
normalization, were declined.

## Acceptance criteria

- [ ] Given the three drifted texts above, when the ticket closes, then each is corrected by a
      `proposed` ADR, or the human has decided to leave it to the next normalization, and this
      ticket's file names that decision.
- [ ] Given a consolidating ADR is chosen, when it is proposed, then its *Supersedes* names each ADR
      it replaces, and its *Applies to* keeps each path they bind.

## Read first

- Touches: `docs/adr/`
- The ADRs named above, their *Decision* and *Enforcement*
- `.claude/skills/propose-adr/SKILL.md`; `.claude/skills/normalize/SKILL.md`, its scope

## Blocked by

- docs/plan/revision-2026-12-23/06-git-configuration-for-another-user-and-selinux.md

## Mode

with the human: only the human accepts an ADR or orders a normalization.
