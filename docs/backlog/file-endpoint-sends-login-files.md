# The API's file endpoint sends a login's file

- **Observed:** on 2026-12-20, by reading the code. The endpoint answers any file the Workspace's
  user may read, with no exception for a login. The threats of the specification and
  SEC-logins-chosen-per-workspace §10 forbid to send such a file. The maintainer keeps the
  prohibition, and the *Threats* name the gap.
- **Where:** `read_file` in `crates/brood-api/src/lib.rs`, at
  `GET /api/v1/workspaces/{name}/file?path=`. The file view of the web UI uses it.
- **Not known:** whether a link to the file, or a copy of it, can be refused as well.
