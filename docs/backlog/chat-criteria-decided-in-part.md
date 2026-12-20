# Tests decide G-35 and G-36 only in part

- **Observed:** on 2026-12-20, in the review of the normalization. For G-35, no test decides that
  the page shows the answers, the tools, and the permissions asked for. For G-36, none decides that
  the user goes on with a conversation that ended, or gets a copy of another. The traceability check
  counts both as tested. The maintainer keeps the criteria.
- **Where:** `crates/brood-api/web/claude.js`, `conversations.js`, and `app.js`. The tests with the
  markers are in `crates/brood-api/tests/api.rs`.
- **The runtime:** the tests in `crates/brood-api/tests/page/` run the page in a headless Chromium.
  The first one decides the list of prompts. Those for the points above are to follow there.
