# A test of a login's file writes one fixed path that parallel runs share

**Observed:** on 2026-12-27, noted while preparing the normalization of PR #156. The test
`the_file_of_a_login_is_not_sent` writes the file `/dev/shm/hosts.yml`, asks the API for it, and
removes it when it ends, also where it fails. Every run on the host uses that one path, outside
the scratch folder of the run. Two runs at once, such as the gates of two worktrees, write over
each other's file, and the first to end removes it while the other still asks for it. The other
still gets `403`, since the endpoint refuses `hosts.yml` by name, so it passes. It then passes
without a file at the path, and no longer shows that the content of a file that exists is
withheld. No failure has been seen; the gap follows from the fixed path.

**Where:** `crates/brood-api/tests/api.rs`, `the_file_of_a_login_is_not_sent`;
[SEC-logins-host-or-none §10](../adr/SEC-logins-host-or-none.md).

Drafted: 2026-12-27
