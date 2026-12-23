# The renewals of Claude Code's shared login were not checked by hand

**Observed:** on 2026-12-23, ticket 01 of `home-gh-git` ran clause 14 of
[OPS-claude-data-kept-per-workspace](../adr/OPS-claude-data-kept-per-workspace.md) on a host with
rootful Docker. No natural renewal of the login came in its session: the inode and the change time
of the host's `.credentials.json` stayed the same. So two checks were not run, and the maintainer
accepted the ADR without them. A `policy-limits.json` that a Workspace writes into the base was not
checked either.

**Where:** two Workspaces in the layout and the host, each with the host's login. A renewal inside
the first must reach the host and the second without a sign-in; a renewal on the host must reach
both Workspaces. A sign-in with `/login` does not count. Observe the renewal by the inode and the
change time of `.credentials.json`, by `stat`, and read none of its content. For
`policy-limits.json`, write one from a Workspace and see by `/status` on the host whether Claude
Code applies it. Record each outcome and Claude Code's version in a revision of the ADR; a failure
supersedes it. The script of ticket 01 sets up the Workspaces; it is not in the repository.

Drafted: 2026-12-23
