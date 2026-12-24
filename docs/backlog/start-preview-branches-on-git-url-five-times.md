# The start preview branches on `git_url` five times

**Observed:** on 2026-12-24, in the second review of `fix/0.10.1`. `preview` asks whether the
source is a Git URL five times: for `into` and `intoFromSetting`, for the folder it reads, in the
bounded read, to split what it read into `into` and `folder`, and for the Workspace's name. Two
arms, one per kind of source, would say it once.

**Where:** `preview` in `crates/brood-api/src/start_preview.rs`.

Drafted: 2026-12-24
