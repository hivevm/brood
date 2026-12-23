# Ticket: decide how git's configuration reaches a container user of another UID and keeps SELinux

## What to build

[SEC-git-config-given-read-only](../../adr/SEC-git-config-given-read-only.md) gives each new
Workspace a copy of the host's git configuration, or a git profile's, as a read-only bind of a
host folder under `brood/git`. Its clause 7 writes those folders `0700` and their files `0600`.
Two consequences stand against other accepted decisions and were left to the maintainer:

- **Another UID.** A container user whose UID differs from the host user's cannot read the copy:
  a Git URL's Workspace in the volume, a rootless engine, or a CI runner whose user is 1001. git
  then fails on every command. The review of ticket 09 of home-gh-git left it to the maintainer
  (hand-off of #112, 936ae4b0, *For the maintainer*). A fix of the modes needs clause 7 amended.
- **SELinux.** The copy is a bind of a host path, so every Workspace with git's configuration is
  created with `label=disable`, a Git URL's in the volume too. That Workspace kept SELinux's
  separation before (SEC-selinux-off-and-no-relabel §3, its first case). The choice of git is
  `host` unless the user says otherwise, so that case now holds almost never. The same hand-off
  names it. The hand-off of release 0.9.0 (3acf7ab6) finds that its clause 2 does not list the copy
  among the binds it counts.

The data of Claude Code met the same two forces in #113 and answered them differently: a Workspace
without the login keeps its data in a volume of its own, which keeps SELinux and goes to the
remote user (OPS-claude-data-kept-per-workspace §8). Its places with the login are host folders of
mode `0700` too, with the same limit for another UID (hand-off of #113, d15275ad, *Unsure*).

The human decides, with the skill `propose-adr`, how a git configuration reaches a container user
of another UID, and whether a Workspace without other host binds keeps SELinux with it. The
options include modes `0755` and `0644` under a `0700` folder, a copy into a volume of the
Workspace at each start, and the status quo with its limits named. The decision supersedes
SEC-git-config-given-read-only, and may supersede SEC-selinux-off-and-no-relabel. Once accepted, a
ticket of its own builds it.

## The human's decision

On 2026-12-23 the human chose the volume: at each start, Brood copies git's configuration into a
volume of the Workspace's own, owned by the container's remote user, as Claude Code's data of a
Workspace without the login is kept since #113. Any UID reads it, and a Workspace without other
host binds keeps SELinux's separation. The modes `0755`/`0644` and the status quo were declined.
The proposed ADR records this choice and these alternatives.

## Acceptance criteria

- [x] Given the options above, when the human has decided, then a `proposed` ADR records the
      decision, its alternatives, and the forces of both ADRs, and supersedes
      SEC-git-config-given-read-only. Met by the proposed SEC-git-config-in-a-volume.
- [x] Given the decision moves clause 2 or 3 of SEC-selinux-off-and-no-relabel, when the ADR is
      proposed, then it names that ADR in `Supersedes`, or says why clause 2's list stays as it is.
      Met: SEC-git-config-in-a-volume §9 and its *Alternatives* say why the list stays.
- [x] Given the proposed ADR, when the ticket closes, then a ticket under `docs/plan/` builds it,
      with an engine test of a container user of another UID that reads the configuration. Met by
      ticket 10 of this revision, blocked by ticket 11, the acceptance.

## Read first

- Touches: `docs/adr/`, `crates/brood-core/src/git_config.rs` (the modes of clause 7)
- `docs/adr/SEC-git-config-given-read-only.md`, `docs/adr/SEC-selinux-off-and-no-relabel.md`,
  `docs/adr/OPS-claude-data-kept-per-workspace.md`, its clause 8
- `.claude/skills/propose-adr/SKILL.md`

## Blocked by

- None (can start immediately)

## Mode

with the human: it is a decision on what of the host a Workspace reads and on SELinux's
separation, which only the human accepts.
