# Resolving a start's folder has no time limit

**Observed:** on 2026-12-23, in the review of ticket 04 of the revision of 2026-12-23. The start
preview and a start resolve their folder with `canonicalize`, through `git::host_parent`, with no
time limit. `GET /api/v1/host/folders` bounds the same kind of access to the host's folders by
10 s (API-host-folders-listed-by-name §5). Where `start.cloneInto` or `into` lies on a network
mount that stops answering, each preview request holds a blocking thread, and a start hangs.

**Where:** `git::host_parent` in `crates/brood-core/src/git.rs`, called from
`crates/brood-api/src/start_preview.rs` and from `git::clone`.

Drafted: 2026-12-23
