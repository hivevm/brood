# No ADR decides a start's 10 second bound

**Observed:** on 2026-12-24, in the second review of `fix/0.10.1`. Since 0.10.1 a start, a
rebuild of a local folder, and the start preview give up a folder that does not answer within 10
seconds, and the preview answers `504`.
[API-host-folders-listed-by-name §5](../adr/API-host-folders-listed-by-name.md) decides that
bound only for `GET /api/v1/host/folders`. The start takes it over in code, and
`docs/ARCHITECTURE.md` says no ADR decides it. Whether it binds future choices, and so needs an
ADR, is the maintainer's call.

**Where:** `PATIENCE` in `crates/brood-core/src/bounded.rs`; the module `bounded` in
`docs/ARCHITECTURE.md`.

Drafted: 2026-12-24
