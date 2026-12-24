# A given-up read leaves its thread, with no cap on their number

**Observed:** on 2026-12-24, in the second review of `fix/0.10.1`. `bounded::within` runs each
read in an OS thread of its own. A read it gives up keeps its thread until the folder answers,
which on a hung mount may be never. Nothing caps the number of such threads; before 0.10.1 the
preview's read ran on tokio's blocking pool, which caps it. The page asks for a start preview on
every key typed into the source field, so a hung `start.cloneInto`, or an absolute local path
typed there, adds a stuck thread per key.

**Where:** `within` in `crates/brood-core/src/bounded.rs`; `askSource` in
`crates/brood-api/web/app.js`.

Drafted: 2026-12-24
