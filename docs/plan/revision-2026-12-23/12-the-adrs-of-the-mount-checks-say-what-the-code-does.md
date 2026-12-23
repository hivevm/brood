# Ticket: the ADRs of the mount checks say what the code does

## What to build

The fixes of release 0.9.1 changed the mount checks. Four of them came from backlog entries:

- a Feature's mount of a host path is refused, a volume with an absolute source included;
- a Git URL's mounts are checked for other clones whatever the logins;
- `refuse_copy` and the mount half of `refuse_ways` are gone, since no source reached them;
- a HOME that is not an absolute path counts as unset. The human said yes to this on 2026-12-23.

No accepted ADR forbids what the code does now, but the text of several still describes the old
checks:

- SEC-logins-given-from-host §4: the mount bullets, a refusal naming `--logins` and the API field
  `logins`, are implemented by no code. The home's rule refuses those mounts without that field.
- SEC-logins-given-from-host §17: "Where the choice is not `host`" reads "whatever the choice" now.
- OPS-programs-brought-from-host-copies §6: a mount of the host user's whole home is no longer
  judged by the choice of logins, and the clause cites an old ADR.
- API-subset-grown-by-accepted-adrs §11: it refuses a Feature's bind of a host path and passes
  volume mounts; the code refuses each mount of a host path and passes named volumes.
- SEC-home-mounted-by-named-folders:
  - its Context, Sources and Follow-ups name `refuse_copy` and `refuse_ways`, and its Follow-up on
    the comment of `refuse_copy` is done;
  - its Out of scope says "binds";
  - SEC-home-mounted-by-named-folders §2 names an unset or empty HOME only, not a relative one.

An accepted ADR changes only through a superseding ADR or a normalization
(NUC-decisions-are-proposed-then-accepted §6). Propose one superseding ADR, or one per ADR where
the decisions do not belong together, through the skill `propose-adr`, and hand it to the human.

## Acceptance criteria

- [ ] Given the proposed successor, when it is read beside the code, then each point above is
      said as the code does it, and nothing else of the old ADRs changes.
- [ ] Given the human's acceptance, when the change lands, then the old ADRs read superseded, each
      `Verifies:` marker names the successor, and `scripts/check-all.sh` passes.

## Read first

- Touches: `docs/adr/`, the files whose `Verifies:` markers cite the superseded ADRs
- `crates/brood-core/src/home.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-devcontainer/src/feature.rs`; `.claude/skills/propose-adr/SKILL.md`

## Blocked by

- None (can start immediately)

## Mode

with the human: only the human accepts an ADR. After release 0.9.1.
