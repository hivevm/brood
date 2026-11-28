# OPS-agents-work-tickets-in-parallel: Claude Code works tickets in parallel under a cap of two

- **Status:** 🟡 proposed
- **Date:** 2026-11-28
- **Deciders:** Brood maintainers
- **Applies to:** every change, and every session that works a ticket under `docs/plan/`
- **Role:** harness

## Context

Brood is a complex project in the sense of the template setup: work spans many sessions, and the
specification plans one Workspace per ticket (G-9). The project has one maintainer, who reviews
every pull request and decides every ADR. With agents the bottleneck moves from writing to
reviewing, so open agent work has to stay below what one human reads.

The catalogue entry [harness](../../.agents/skills/propose-adr/concepts/harness.md) offers three
forms. *One agent, the human reviews every change* fits a one-person project but leaves the plan's
independent tickets waiting in a queue. *Implementer and reviewer apart* is part of every form
here, since [`AGENTS.md` §5](../../AGENTS.md#5-quality-bar--definition-of-done) forbids a session
reviewing its own change. *Parallel tickets under a cap* fits the plan of the first feature, whose
tickets after the tracer bullet fork into independent branches.

The parts the specification's threats protect are the Exec Tunnel, the placement of the Brood
Server, the credentials a Workspace mounts, and the protocol between client and server. A wrong
result there costs more than one revert, because a released protocol binds every server already
placed.

## Decision

We will let Claude Code work tickets in parallel worktrees, at most two open at once, reviewed in
a fresh session, with one maintainer deciding.

1. **Decider.** The maintainer team `@hivevm/maintainers` decides every ADR and every change to the
   specification. The `Deciders` line of each ADR names them as Brood maintainers.
2. **Implementer.** Claude Code with the model `claude-opus-5-5` must implement a ticket. The
   command that starts it without a human is `claude -p "<prompt>" --model claude-opus-5-5`. The
   command that continues a session is `claude --continue`.
3. **Reviewer.** A fresh Claude Code session with the model `claude-opus-5-5` must review each
   change through the `review` skill. A light review and a search whose answer is a conclusion
   may run on `claude-haiku-5-5`.
4. **Isolation.** Each ticket must run in a git worktree of its own under `.scratch/`, inside the
   one Dev Container of the repository.
5. **Cap.** At most two tickets worked by an agent may be open at once, counted as claimed
   branches without a merged or closed pull request.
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
- Brood running its own tickets in Workspaces, which a later ADR may take up once G-9 works.

## Latitude

- The form of the harness may grow, as the
  [catalogue](../../.agents/skills/propose-adr/concepts/harness.md) says, by a superseding ADR.

## Alternatives considered

- **One agent, the human reviews every change** — the smallest form. It leaves the independent
  tickets of the plan in a queue, and the project is to prove the parallel model it builds.
- **A cap of three** — more throughput than one maintainer reviews at the start.
- **Sonnet implements, Opus reviews** — a weaker implementer on a protocol whose mistakes cost
  more than a revert.
- **A container per ticket** — what Brood itself will offer. Until G-9 works, worktrees in one
  container are the means at hand.

## Sources / Prior art

- Birgitta Böckeler, *Harness engineering* —
  <https://martinfowler.com/articles/harness-engineering.html>.
- Addy Osmani, *Agentic autonomy levels* — <https://addyosmani.com/blog/agentic-autonomy-levels/>.
- The catalogue entry [harness](../../.agents/skills/propose-adr/concepts/harness.md).

## Consequences

- Positive: two independent tickets progress while the maintainer reviews, and the review stays
  in a fresh context.
- Negative / trade-offs: two parallel sessions pay two starts and two reviews. A collision of
  branches costs a rework and a review of the whole branch.
- Negative / trade-offs: with one maintainer, the Code Owners review stays off. The rule alone
  guards the status flip and the specification.
- Follow-ups: whether Brood works its own tickets in Workspaces once G-9 works.

## Enforcement

**Not mechanically decidable:** who decides, which model runs, and how many tickets are open are
facts outside the tree. The git hooks and the required checks hold what the harness relies on
mechanically, and `scripts/sensor-plan-frontier.sh` lists the tickets a dispatching session may
claim.
