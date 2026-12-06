# Ticket: The UI lists the Sessions of each Workspace and attaches to them

## What to build

The local API lists the Sessions of a Workspace and attaches a terminal's WebSocket to one by its
id. The web UI shows the Sessions beside the selected Workspace: kind, command, state, attached
or not. A click attaches, and starting a terminal or Claude Code starts a new Session. Closing
the view or the tab detaches. A takeover by another client shows a notice in place of the
terminal.

## Acceptance criteria

- [ ] Given a Workspace with a shell Session started by `brood shell`, when the UI lists the
  Workspace's Sessions, then the shell appears with its id, command, and state.
- [ ] Given that Session, when the user opens it in the UI, then the terminal shows its kept
  output and drives it, and the CLI client is told it was taken over.
- [ ] Given a Session open in the UI, when the user closes the tab, then the Session keeps running
  and the list shows it as not attached.
- [ ] Given a Session that exited, when the UI opens it, then it shows its kept output and its exit
  status, and the list drops it afterwards.
- [ ] The new endpoints check the token and the origin as every other endpoint does, and
  `docs/API.md` describes them.

## Read first

- Touches: `crates/brood-api/src/lib.rs`, `crates/brood-api/web/`, `crates/brood-api/tests/api.rs`,
  `docs/API.md`, `docs/ARCHITECTURE.md`, `README.md`
- API-ui-through-local-http-api; API-sessions-outlive-their-client, clauses 3, 6, 7, and 9.
- G-12 and G-15 of the specification. Glossary: Session, Workspace.
- *How it runs*, `brood serve`, in `docs/ARCHITECTURE.md`.
- Seam: the API tests in `crates/brood-api/tests/api.rs` with the fake Backend.

## Blocked by

- docs/plan/persistent-sessions/02-terminal-sessions.md

## Mode

with the human: whether the UI reads well is judged by eye, which no test decides.
