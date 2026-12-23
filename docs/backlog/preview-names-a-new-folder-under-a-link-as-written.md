# The start preview cannot pair a first start into a new folder under a link

**Observed:** on 2026-12-23, in the work on ticket 04 of the revision of 2026-12-23 (the start
preview pairs a clone through a linked folder). The preview now resolves `into` as a start does,
but only a folder that exists. A folder that does not exist yet stands as written, as that
ticket's second criterion asked. A start creates it and records the resolved path. So on a host
whose `/home` is a link to `/var/home`, the first start into a new folder under `/home` records
`/var/home/...`, the preview named `/home/...`, and the page cannot pair the two.

**Where:** `crates/brood-api/src/start_preview.rs` and `git::host_parent` in
`crates/brood-core/src/git.rs`. Resolving the deepest folder that exists and keeping the rest
as written, as `claude::resolved` in `crates/brood-core/src/claude.rs` does, would name the path
the start records.

Drafted: 2026-12-23
