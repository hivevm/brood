# The listing's `504` for the cap is in no ADR

**Observed:** on 2026-12-24, in the second review of patch 0.10.2. Since patch 0.10.2 the listing
of the host's folders also answers `504` where 16 bounded reads have not answered yet.
[API-host-folders-listed-by-name §5](../adr/API-host-folders-listed-by-name.md) names `504` only
for a folder that does not answer within 10 seconds, and its *Enforcement* calls the `504` not
mechanically decidable, while a test now decides the cap's. The design revision supersedes the
ADR, or decides that the cap's refusal is part of the `504` that section names.

**Where:** `crates/brood-api/src/host_folders.rs`; the count is `Pending` in
`crates/brood-core/src/bounded.rs`.

**Decided:** on 2026-12-24 the maintainer counted the listing toward the cap, and left the record
of it to the backlog.

Drafted: 2026-12-24
