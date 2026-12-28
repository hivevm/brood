# The chat warns of another writer only with the host's login

**Observed:** on 2026-12-28, at the acceptance of
[API-chat-holds-one-open-claude §10](../adr/API-chat-holds-one-open-claude.md). The clause asks the
web UI to warn before the first prompt in a conversation opened from the list, and to offer the
copy, with the host's login or without. The reason is a Claude Code of the same container that
Brood did not start. The web UI still warns only where the Workspace has a login, and its words
name a Claude Code on the host or in another container that shares the logins.

**Where:** the branch `chat.foreign && selected.logins !== "none"` of the chat's state in
`crates/brood-api/web/app.js`, and the page test that shows that warning.

Drafted: 2026-12-28
