# Ticket: the maintainer accepts the five ADRs, the citations move by the map, and the specification and glossary follow

## What to build

The maintainer accepts the five proposed ADRs of this plan, after ticket 01 revised or confirmed
OPS-claude-data-kept-per-workspace. No other ticket of this plan starts before this one closes.
The session drafts; the maintainer decides and lands what only a human may.

- The two superseding ADRs are accepted and their predecessors flip to superseded in the same
  change, by the steps of `propose-adr` for a superseding ADR: a map under `.scratch/` with the
  lines `SEC-logins-one-source-per-program SEC-logins-given-from-host` and
  `API-settings-file-of-named-keys API-settings-file-with-program-keys`, checked with
  `remap.sh --check`, then applied.
- The three new ADRs are accepted by the maintainer's decision, recorded on this plan. An accepted
  ADR that no test cites fails `scripts/check-traceability.sh`, and none of the three has a test
  yet. So each status line flips with the first ticket whose tests cite it:
  SEC-home-mounted-by-named-folders with ticket 03, SEC-git-config-given-read-only with ticket 09,
  and OPS-claude-data-kept-per-workspace with ticket 12.
- G-34 conflicts with SEC-logins-given-from-host: it names a profile as a source. The
  specification wins over an ADR (NUC-decisions-are-proposed-then-accepted §7), so its change lands
  no later than this acceptance.

## Acceptance criteria

- [ ] Given the maintainer's acceptance, when the change lands, then SEC-logins-given-from-host and
      API-settings-file-with-program-keys are accepted, their predecessors are superseded, and no
      `Verifies:` marker names a superseded ADR (NUC-decisions-cite-tests §6).
- [ ] Given the map, when it is applied, then each citation outside `docs/adr/` moves, the
      overview, the handbook, and the comments included, and what `remap.sh` lists as left is
      rewritten by hand.
- [ ] Given the three new ADRs, when the change lands, then each is accepted or its acceptance is
      recorded on this plan with the ticket whose tests flip it, and `scripts/check-traceability.sh`
      passes.
- [ ] Given the session's draft, when the maintainer lands it, then G-34 says "from the host or
      none, for each program", and names the default of `gh` by a GitHub remote
      (SEC-logins-given-from-host, *Consequences*).
- [ ] Given the session's drafts, when the maintainer decides them, then the specification has a
      criterion for the git configuration of a new Workspace (SEC-git-config-given-read-only,
      *Follow-ups*), and one for where Claude Code's data lies and what a removal does with it
      (OPS-claude-data-kept-per-workspace, *Follow-ups*). Each names the accepted ADRs whose basis
      it moves (NUC-documents-are-fixed §2).
- [ ] Given the acceptance, when it lands, then the glossary's entry *Profile* is gone and an entry
      *git profile* stands, with *Profile* under its _Avoid:_ only where the maintainer wants it
      (SEC-logins-given-from-host, SEC-git-config-given-read-only, *Follow-ups*).
- [ ] Given the change, when `scripts/check-all.sh` runs, then it passes.

## Read first

- Touches: `docs/adr/` (the five ADRs, their predecessors, `README.md`), `docs/SPECIFICATION.md`
  (G-34 and the new criteria), `docs/GLOSSARY.md`, and each file the map moves.
- the section *The acceptance of a superseding ADR* of `.agents/skills/propose-adr/SKILL.md`, and
  `.agents/skills/normalize/remap.sh`, its header.
- NUC-decisions-are-proposed-then-accepted §5 and §7, NUC-documents-are-fixed §2 and §5,
  NUC-decisions-cite-tests §3 and §4.
- Each ADR's *Consequences* for its clause map, and its *Follow-ups*.
- The commit `ba91f3a` for how an earlier plan recorded an acceptance whose status lines flip with
  their tests.
- Seam: `scripts/check-traceability.sh` and `scripts/check-docs.sh`.

## Blocked by

- docs/plan/home-gh-git/01-verify-claude-base-by-hand.md

## Mode

with the human: only the maintainer accepts an ADR and lands a change of the specification, and
everything under `docs/adr/` stays with the maintainer (OPS-agents-work-tickets-in-parallel §6).
Stop: once the maintainer has decided each ADR and each draft, or where a draft is refused twice;
the session then leaves the drafts under `.scratch/` and hands off.
