# The chat's model menu keeps the models of an old answer of Claude Code

**Observed:** on 2027-01-01 the human's Workspace ran Claude Code 2.1.352. Asked by
`initialize` in stream-json mode, it named Opus 5.6 and Sonnet 5.6. The model menu of the chat
did not list them. The same version in this repository's Dev Container names neither, so which
models Claude Code names depends on the account or the server, not on its version, and it
changes while a Claude Code runs.

The page asks for the models only when it starts a Claude Code for the chat, and keeps the answer
with the chat in the browser's storage. A chat that attaches to a Claude Code already running
does not ask again. A new chat shows the models of the chat before, marked, until its own Claude
Code answers. So the menu lists the models of the answer from the last start, however old. The
human's list matched a Claude Code that named no 5.6 model. Whether the chat's process had
started before the models were offered was not confirmed.

**Where:** `crates/brood-api/web/app.js`, `openClaude`: `claude.initialize()` is called only
after `startHeld`, and the branch that returns `attachTo` asks nothing. The list is kept by
`saveChat` and read back by `chatOf`. `modelsIn` in `crates/brood-api/web/claude.js` drops none
of the models named. To reproduce, start a chat, let Claude Code name new models afterwards (in a
page test, change `models.json` of the stand-in Claude Code), and reload the page or open the
menu: the old list stays until a Claude Code starts anew.

Drafted: 2027-01-01
