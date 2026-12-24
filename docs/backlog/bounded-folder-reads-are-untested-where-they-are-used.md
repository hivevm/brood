# No test decides where a folder's read is bounded

**Observed:** on 2026-12-24, in the second review of `fix/0.10.1`. Since 0.10.1 a start of a local
folder, a clone into a host folder, and the start preview give up a folder that does not answer
within 10 seconds, and the preview answers `504`. Only the helper is tested, in
`crates/brood-core/src/bounded.rs`. Removing any of its three calls keeps the suite green, and so
does removing the preview's `504`. No test can make a folder hang
([API-host-folders-listed-by-name](../adr/API-host-folders-listed-by-name.md), *Enforcement*), so
a test needs a seam: a read the test can make hang, handed to the code that bounds it.

**Where:** `plan_by_folder` in `crates/brood-core/src/workspace.rs`, the clone into a host folder
in `crates/brood-core/src/git.rs`, and `preview` in `crates/brood-api/src/start_preview.rs`.

Drafted: 2026-12-24
