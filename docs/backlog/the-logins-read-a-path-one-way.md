# The logins read a host path one way, the home's rule two

**Observed:** on 2026-12-27, in the normalization of PR #156.
[SEC-logins-host-or-none-chosen §1](../adr/SEC-logins-host-or-none-chosen.md) compares a mount's
source with the
host's login folders "with `..` removed and every symbolic link resolved", one reading.
[SEC-home-via-workspace-and-logins §2](../adr/SEC-home-via-workspace-and-logins.md) asks Brood to
read every host path by two readings, the kernel's and the text's, and by no other.
[OPS-claude-data-kept-per-workspace §1](../adr/OPS-claude-data-kept-per-workspace.md) cites the
logins' clause for the data folder. A normalization changes no decision, so both stayed.

**Where:** the three clauses above.

Drafted: 2026-12-27
