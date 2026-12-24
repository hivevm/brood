# Only a start's first read of its folder is bounded

**Observed:** on 2026-12-24, in the second review of `fix/0.10.1`. A start bounds its first read
of its folder by 10 seconds. That holds where the mount already hangs, since the first read then
blocks. Where cached attributes let the first read answer, such as within NFS's `actimeo`, the
reads after it have no bound and can hang the start: `refuse_host_links` of `.git/config` in a
clone, and the reads of `plan_folder`, `asks_first`, `container_of_clone`, and
`refuse_links_to_definition`.

**Where:** `plan_by_folder` and the functions it calls in `crates/brood-core/src/workspace.rs`;
the clone into a host folder in `crates/brood-core/src/git.rs`.

Drafted: 2026-12-24
