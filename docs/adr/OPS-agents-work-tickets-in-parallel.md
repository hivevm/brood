# OPS-agents-work-tickets-in-parallel: Claude Code works tickets in parallel under a cap of two

- **Status:** 🟢 accepted
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** every change, and every session that works a ticket under `docs/plan/`
- **Role:** harness

## Context

Brood is a complex project in the sense of the template: its work spans many sessions, and a
plan under `docs/plan/` cuts it into tickets, of which several are often independent. The
project has one maintainer, who reviews every pull request and decides every ADR. With agents the
bottleneck moves from writing to reviewing, so open agent work has to stay below what one human
reads.

The catalogue entry [harness](../../.agents/skills/propose-adr/concepts/harness.md) offers three
forms:

- *One agent, the human reviews every change* fits a one-person project, but leaves independent
  tickets waiting in a queue.
- *Implementer and reviewer apart* is part of every form here, since
  [`AGENTS.md` §5](../../AGENTS.md#5-quality-bar--definition-of-done) forbids a session to review
  its own change.
- *Parallel tickets under a cap* fits a plan whose tickets fork into independent branches after
  the tracer bullet.

Some parts of Brood cost more than one revert when they go wrong:

- the Exec Tunnel and the placement of the Brood Server
  ([SEC-servers-placed-and-pruned](SEC-servers-placed-and-pruned.md));
- the credentials a Workspace mounts
  ([SEC-logins-host-or-none-chosen](SEC-logins-host-or-none-chosen.md));
- the protocol between client and server, since a released protocol binds every Brood Server
  already placed (G-2).

Brood itself starts a container per ticket: a Ticket Workspace, started from a local folder or a
Git URL (G-5, G-6) and named after its ticket
([ARC-workspace-paths-and-clone-targets §3](ARC-workspace-paths-and-clone-targets.md)), with
Claude Code run in it (G-33). This harness does not rely on it yet: the tickets of Brood run in
worktrees of the one Dev Container of this repository.

## Decision

We will let Claude Code work tickets in parallel worktrees, at most two open at once, reviewed in
a fresh session, with one maintainer deciding.

1. **Decider.** The maintainer team `@hivevm/maintainers` decides every ADR and every change to the
   specification. The `Deciders` line of each ADR names them as Brood maintainers.
2. **Implementer.** Claude Code with the model `claude-opus-5-5` must implement a ticket. The
   command that starts it without a human is `claude -p "<prompt>" --model claude-opus-5-5`. The
   command that continues a session is `claude --continue`.
3. **Reviewer.** A fresh Claude Code session with the model `claude-opus-5-5` must review each
   change through the `review` skill. A light review, and a search whose answer is a conclusion,
   may run on `claude-haiku-5-5`.
4. **Isolation.** Each ticket must run in a git worktree of its own under `.scratch/`, inside the
   one Dev Container of the repository.
5. **Cap.** At most two tickets worked by an agent may be open at once. An open ticket is a
   claimed branch without a merged or closed pull request.
6. **Never unattended.** An agent must not work these parts without the maintainer in the
   session:
   - the Exec Tunnel and the placement of the Brood Server in a Workspace;
   - the mounts of credentials into a Workspace;
   - the protocol in `brood-proto`;
   - everything under `docs/adr/` and `docs/SPECIFICATION.md`.
7. **Claims.** The dispatching session claims a ticket in the one repository it shares with its
   worktrees, as the `work-tickets` skill says. No push carries a claim.

**Out of scope:**

- the plan in the host's issues instead of the tree;
- a second maintainer, and a split of decisions by path;
- Brood running its own tickets in Ticket Workspaces, which a later ADR may take up.

## Latitude

- The form of the harness may grow by a superseding ADR, as the
  [catalogue](../../.agents/skills/propose-adr/concepts/harness.md) says.

## Alternatives considered

- **One agent, the human reviews every change** — the smallest form. It leaves the independent
  tickets of a plan in a queue, where the project sets out to prove the parallel model it builds.
- **A cap of three** — more open work than one maintainer reviews.
- **Sonnet implements, Opus reviews** — a weaker implementer on a protocol whose mistakes cost
  more than a revert.
- **A container per ticket** — what Brood itself offers as a Ticket Workspace. The worktrees in
  one container stay the means of this repository until a later ADR moves the harness onto Brood.

## Sources / Prior art

- Birgitta Böckeler, *Harness engineering* —
  <https://martinfowler.com/articles/harness-engineering.html>.
- Addy Osmani, *Agentic autonomy levels* — <https://addyosmani.com/blog/agentic-autonomy-levels/>.
- The catalogue entry [harness](../../.agents/skills/propose-adr/concepts/harness.md).

## Consequences

- Positive: two independent tickets progress while the maintainer reviews, and each review runs
  in a fresh context.
- Negative / trade-offs: two parallel sessions pay two starts and two reviews. A collision of
  branches costs a rework and a review of the whole branch.
- Negative / trade-offs: with one maintainer, the Code Owners review stays off. The rule alone
  guards the status flip and the specification.
- Follow-ups: whether Brood works its own tickets in Ticket Workspaces.

## Enforcement

**Not mechanically decidable:** who decides, which model runs, and how many tickets are open are
facts outside the tree. The git hooks and the required checks hold what the harness relies on
mechanically. The sensor `nuc sense plan-frontier` lists the tickets a dispatching session may
claim, as the `work-tickets` skill runs it.
