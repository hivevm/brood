# Ticket: verify by hand that Claude Code's shared base holds one login, loads the seed, and applies no copy a Workspace wrote

## What to build

Nothing is built. With a real login, the maintainer and the session check the layout of
OPS-claude-data-kept-per-workspace before it ships, as its clause 14 asks. On the maintainer's word
of 2026-12-22, this ticket runs after tickets 12 to 14 and before their pull request is pushed, so
Brood lays the layout itself: two Workspaces that `brood up` starts with Claude Code's login, each
with the host's Claude Code folder as the base, every top-level entry but the shared ones of clause
7 read-only over it (clause 6), a folder of each Workspace's own at each place of clause 5,
`rm-guard/` and `state/` among them, the host's `plugins/` read-only at `/brood/claude-plugins`,
and `CLAUDE_CONFIG_DIR` and `CLAUDE_CODE_PLUGIN_SEED_DIR` set.

The maintainer accepted the ADR on 2026-12-22; its status line flips with this ticket. Where a
check fails, the outcome is a revision of the ADR, a commit of ADRs only, and the change of the
code of tickets 12 to 14 it asks, before the pull request is pushed
(OPS-claude-data-kept-per-workspace §14). The maintainer says whether such a revision needs their
word again.

## Acceptance criteria

- [ ] Given two Workspaces in the layout and the host, when Claude Code in the first makes a
      natural renewal within the access token's lifetime, observed by the inode and the change time
      of the host's `.credentials.json`, then the host and the second Workspace use the new login
      without a sign-in (OPS-claude-data-kept-per-workspace §4, §14). A sign-in with `/login` does
      not count. Nobody reads the file's content.
- [ ] Given the same, when Claude Code on the host makes such a renewal, then both Workspaces use
      the new login (OPS-claude-data-kept-per-workspace §14).
- [ ] Given a Workspace whose settings files are bound read-only, when Claude Code starts in it,
      then it starts and runs a turn (OPS-claude-data-kept-per-workspace §14).
- [ ] Given plugins the host installed, when Claude Code starts in a Workspace, then they load
      from the seed at `/brood/claude-plugins`, and Claude Code writes its own data of plugins in
      the Workspace's `plugins/` (OPS-claude-data-kept-per-workspace §5, §6, §14).
- [ ] Given a `remote-settings.json` or `policy-limits.json` that a Workspace wrote into the base,
      when the host's Claude Code starts, then the session records whether Claude Code applies it,
      and how that was decided (OPS-claude-data-kept-per-workspace §7, §14, *Consequences*).
- [ ] Given a hook script or a status line script in the host's folder, when a Workspace tries to
      write it, then the write fails (OPS-claude-data-kept-per-workspace §6).
- [ ] Given the outcome, when the session ends, then the version of Claude Code, the engine, and
      each result stand in a revision of OPS-claude-data-kept-per-workspace for the maintainer,
      also where every check passed (*Enforcement*, *Clause 14 by hand*).

## Read first

- Touches: `docs/adr/OPS-claude-data-kept-per-workspace.md` (a revision only, with the maintainer);
  the host's Claude Code folder, by the names, inodes and times of its entries alone.
- The ADR whole, its clauses 4 to 8 and 14, and its *Sources*: `claude-directory`, `env-vars`,
  `authentication`, and the plugin pages it links.
- SEC-logins-given-from-host §1, §3, §9, §10: the host's folder, and that no secret passes through
  Brood.
- Glossary: *Login*, *Workspace*.
- The renewal: the session waits for a natural one within the access token's lifetime, or the
  maintainer forces one by setting the token's expiry in the past on a copy. The session observes
  it by the inode and the change time of `.credentials.json` alone.
- Seam: none in CI; a run by hand of `brood up` on a host with Podman or Docker.

## Blocked by

- docs/plan/home-gh-git/12-claude-data-with-login.md
- docs/plan/home-gh-git/13-claude-data-withheld-and-rebuilt.md
- docs/plan/home-gh-git/14-claude-data-kept-and-removed.md

## Mode

with the human: it needs the maintainer's real login, and its outcome revises an ADR, which only
the maintainer decides (OPS-agents-work-tickets-in-parallel §6). Stop: after the seven checks, or
where the Workspaces cannot be started in the layout within two attempts; the session then writes
what it saw into the revision and hands off.
