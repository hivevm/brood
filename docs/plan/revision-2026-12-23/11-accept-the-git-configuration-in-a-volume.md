# Ticket: accept or reject SEC-git-config-in-a-volume

## What to build

The human reads the proposed SEC-git-config-in-a-volume and accepts or rejects it. On acceptance,
the same change flips SEC-git-config-given-read-only to superseded and moves the citations of the
superseded ADR to the successor, by section 5 of the skill `propose-adr`. A citation in
`docs/SPECIFICATION.md` is the human's to move.

## Acceptance criteria

- [ ] Given the proposed ADR, when the human decides, then its status line reads accepted or
      rejected, and on acceptance SEC-git-config-given-read-only reads superseded by it.
- [ ] Given the acceptance, when the change lands, then `scripts/check-docs.sh` and
      `scripts/check-all.sh` pass, and each `Verifies:` marker names the successor.

## Read first

- Touches: `docs/adr/`, the files whose `Verifies:` markers cite SEC-git-config-given-read-only
- `docs/adr/SEC-git-config-in-a-volume.md`; `.claude/skills/propose-adr/SKILL.md`, section 5

## Blocked by

- None (can start immediately)

## Mode

with the human: only the human accepts an ADR.
