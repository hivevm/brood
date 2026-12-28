# The page shows the baseline colours before its settings apply

**Observed:** on 2026-12-28, in the review of the choice of colours on `feat/facet-design-system`.
`settings.js`, a deferred module, sets `data-theme` and `data-h5-theme` on the root only once it
runs. Until then a reload shows facet's baseline, terracotta and warm greys, and the system's
scheme, and then the colours and the scheme the user chose. The scheme flashed before; a preset
makes it more visible.

**Where:** `crates/brood-api/web/settings.js`, `apply`; `crates/brood-api/web/index.html`, its
`<head>`.

**Decided:** not yet. One way is a small inline script in the `<head>` that reads `brood.settings`
from `localStorage` and sets both attributes before the first paint; the page sets no content
security policy today; one added later has to allow it.

Drafted: 2026-12-28
