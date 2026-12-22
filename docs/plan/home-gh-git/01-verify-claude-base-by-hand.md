# Ticket: verify by hand that Claude Code's shared base holds one login, loads the seed, and applies no copy a Workspace wrote

## What to build

Nothing is built. With a real login, the maintainer and the session check the layout of
OPS-claude-data-kept-per-workspace before it is accepted, as its clause 14 asks. Brood does not make
this layout yet, so the session lays it by hand with the engine: two containers, each with the
host's Claude Code folder bound writable as the base, every top-level entry but the shared ones of
clause 7 bound read-only over it (clause 6), a folder of each container's own bound at each place of
clause 5, `rm-guard/` and `state/` among them, the host's `plugins/` read-only at
`/brood/claude-plugins`, and `CLAUDE_CONFIG_DIR` and `CLAUDE_CODE_PLUGIN_SEED_DIR` set.

The maintainer accepted the ADR on 2026-12-22, before this ticket ran; its status line flips only
with ticket 12, which waits for this ticket. Where a check fails, the outcome is a revision of the
ADR, a commit of ADRs only, before ticket 12 starts (OPS-claude-data-kept-per-workspace §14). The
maintainer says whether such a revision needs their word again.

## Acceptance criteria

- [ ] Given two containers in the layout and the host, when Claude Code in the first makes a
      natural renewal within the access token's lifetime, observed by the inode and the change time
      of the host's `.credentials.json`, then the host and the second container use the new login
      without a sign-in (OPS-claude-data-kept-per-workspace §4, §14). A sign-in with `/login` does
      not count. Nobody reads the file's content.
- [ ] Given the same, when Claude Code on the host makes such a renewal, then both containers use
      the new login (OPS-claude-data-kept-per-workspace §14).
- [ ] Given a container whose settings files are bound read-only, when Claude Code starts in it,
      then it starts and runs a turn (OPS-claude-data-kept-per-workspace §14).
- [ ] Given plugins the host installed, when Claude Code starts in a container, then they load
      from the seed at `/brood/claude-plugins`, and Claude Code writes its own data of plugins in
      the container's `plugins/` (OPS-claude-data-kept-per-workspace §5, §6, §14).
- [ ] Given a `remote-settings.json` or `policy-limits.json` that a container wrote into the base,
      when the host's Claude Code starts, then the session records whether Claude Code applies it,
      and how that was decided (OPS-claude-data-kept-per-workspace §7, §14, *Consequences*).
- [ ] Given a hook script or a status line script in the host's folder, when a container tries to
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
- Seam: none in CI; a run by hand on a host with Podman or Docker.

## Blocked by

- None (can start immediately)

## Mode

with the human: it needs the maintainer's real login, and its outcome revises an ADR, which only
the maintainer decides (OPS-agents-work-tickets-in-parallel §6). Stop: after the seven checks, or
where the layout cannot be built by hand within two attempts; the session then writes what it saw
into the revision and hands off.
