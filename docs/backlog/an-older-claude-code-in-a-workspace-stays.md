# An older Claude Code in a Workspace stays, and the chat's menus offer its models

**Observed:** on 2026-12-25, by the maintainer. The model menu of a chat offered "Opus", "Fable",
"Sonnet", "Haiku", and "Default (Opus)", without versions and without *More models*. The web UI
of Claude offered "Opus 5.6", "Sonnet 5.6", and more under *More models*. Since 0.10.1 the page
builds the menu from the answer of the Workspace's Claude Code to `initialize`, so the names came
from that Claude Code. Its version was not checked; the Claude Code 2.1.352 of Brood's Dev
Container answers "Opus 5.5" and the like, with *More models*. A start installs Claude
Code only where the Workspace lacks it
([OPS-programs-installed-from-host-copies](../adr/OPS-programs-installed-from-host-copies.md)).
One the Workspace has already is never brought up to the host's version, and nothing tells the
user that it is older. The chat also keeps the last answer, and a new chat takes it over, until the
next process of Claude Code answers. Which Workspace it was was not recorded.

**Where:** `provide_claude` in `crates/brood-api/src/after_start.rs`, which asks `has_claude` and
installs only where it answers no; `keptModels` and the chat's `models` in
`crates/brood-api/web/app.js`.

Drafted: 2026-12-25
