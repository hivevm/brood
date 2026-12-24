# A re-read of the settings can overwrite a field the user is still typing in

**Observed:** on 2026-12-23, in the work on ticket 03 of the revision of 2026-12-23 (a quick
second click in the settings sends what it shows). Since that fix, `askHost` counts, for each
key, the changes not yet read back. A re-read leaves a control alone while a change of its key
is still waiting. Only a `change` event counts as a change. A text or number field the user is
typing in has sent no `change` event yet. A re-read that a change of another key queued then
writes the API's value into that field, and what the user typed so far is lost.

**Where:** `askHost`, `applyHost` and `showLogins` in `crates/brood-api/web/settings.js`. Guarding
the focused field alone is not the fix. It would keep a refused value shown after Enter. Ticket 03's
third criterion wants the API's value shown after a refused change. A fix keeps both: the typed
text survives a re-read queued by another key, and a refused value of its own key is replaced.

The *Reset* of a section goes through `changeHost` too, so its keys count as changing. A re-read
queued before it leaves each control on the user's old value until the reset's own re-read lands.
That is brief and ends right, but a fix of the field should keep it so.

Drafted: 2026-12-23
