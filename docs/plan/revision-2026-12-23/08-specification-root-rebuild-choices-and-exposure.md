# Ticket: the specification says what the work since 2026-12-22 moved past

## What to build

The design revision of 2026-12-23 read the criteria that home-gh-git named as served, and those
that `Verifies:` markers cite in the directories it counted. The work moved past four of them. The
specification is the human's (NUC-documents-are-fixed §2), so this ticket drafts each change and
the accepted ADRs it would move. The human lands what they accept.

1. **G-34, a login withheld from root.** G-34 gives the login of Claude Code "as the user
   chooses". Under a rootful engine, Brood withholds that login from a new container whose remote
   user is root, and the phase `claude-login-withheld` says why
   (OPS-claude-data-kept-per-workspace §4, ticket 01 of home-gh-git). Draft, added to G-34: "Under
   a rootful engine, a Workspace whose remote user is root gets no login of Claude Code, and the
   system shall say why and how to get it."
2. **G-38, what a rebuild keeps.** G-38 keeps a rebuilt Workspace's source alone. A rebuild keeps
   the logins, the display, the choice of git, and Claude Code's data too, and an option of the
   call wins over each (API-workspace-rebuilt-from-its-definition §5,
   SEC-git-config-given-read-only §11, OPS-claude-data-kept-per-workspace). `brood rebuild
   --logins` chooses logins, which neither G-34 nor G-38 says (hand-off of #111, c9319dec,
   *Unsure*). Draft, added to G-38: "It shall keep the choices the Workspace was started with, its
   logins, display, git configuration, and Claude Code's data, unless the user names another at
   the rebuild."
3. **G-37, "within seconds".** The tests bound a change of the telemetry settings by 20 s, while
   OPS-one-collector-shown-per-signal says 10 s (hand-off of #106, 8261b15f, *Unsure*). Draft:
   G-37 names the bound the human chooses, and the tests and the ADR follow it.
4. **An `appPort` exposed on a host address.** Since #114, an `appPort` that names a host address
   is served there, beyond the loopback, and a Git URL's only with the user's permission
   (API-daemon-exposes-app-ports). No criterion says so. That ADR decided that `appPort` is not
   part of G-18, so the specification does not change. The revision asks the human again, since
   exposure beyond the loopback is what a user sees and the threats weigh. Draft, a new criterion:
   "When a Workspace's Definition names an `appPort` with a host address, the system shall serve
   that port on that address, a Git URL's only where the user allows it."

## The human's decision

On 2026-12-23 the human accepted drafts 1, 2, and 4 as written. For draft 3, the bound is 10
seconds: G-37 names it, as OPS-one-collector-shown-per-signal already does, and the tests that wait
up to 20 seconds wait up to 10. The human lands the change of the specification.

## Acceptance criteria

- [ ] Given each draft above, when the human has read it, then the human has landed it, changed it,
      or declined it, and this ticket's file names each outcome.
- [ ] Given a landed change, when the ticket closes, then each accepted ADR the change moves is
      named in its hand-off, and each test that verifies the changed criterion cites it.
- [ ] Given draft 3, when the bound is chosen, then the tests of G-37 and
      OPS-one-collector-shown-per-signal decide that bound.

## Read first

- Touches: `docs/SPECIFICATION.md`, the human's alone
- `docs/adr/OPS-claude-data-kept-per-workspace.md`, its clause 4;
  `docs/adr/API-workspace-rebuilt-from-its-definition.md`, its clause 5;
  `docs/adr/OPS-one-collector-shown-per-signal.md`, `docs/adr/API-daemon-exposes-app-ports.md`
  (its *Context*, *The specification*)
- [NUC-documents-are-fixed §2](../../adr/NUC-documents-are-fixed.md)

## Blocked by

- None (can start immediately)

## Mode

with the human: only the human changes the specification.
