# The page pairs a start of a local folder by the path typed, not the one recorded

**Observed:** on 2026-12-23, in the work on ticket 04 of the revision of 2026-12-23. For a start
of a local folder, not a Git URL, the page finds the Workspace the start made by the path the user
typed. `plan_folder` records the resolved folder. Where the typed path runs through a symbolic
link, such as `/home` to `/var/home`, the two differ and the page does not pair the start with its
Workspace. Ticket 04 closed the same gap for a Git URL's clone folder only.

**Where:** the pairing in `crates/brood-api/web/app.js` (near line 922), and `plan_folder` in
`crates/brood-core/src/workspace.rs`. The folder the page compares should come from `brood-core`,
for example through the start preview, so that the page works out no path rule of its own
(API-ui-through-local-http-api §1).

Drafted: 2026-12-23
