# Ticket: End a Session by its id, and choose the detach keys

## What to build

The tracer bullet of API-sessions-with-watchers.
- `brood kill <id> [--signal <name>]` sends a Session's process group a signal by a new call,
  without an attach. `SIGTERM` is the default. The UI gets a button "End" in its Sessions tab, and
  the local API an endpoint.
- The CLI reads the detach keys from `--detach-keys` (on `shell`, `claude`, and `attach`) or
  `BROOD_DETACH_KEYS`, in `docker`'s format. Ctrl-P Ctrl-Q stays the default.
- The protocol rises.

## Acceptance criteria

- [ ] Given a running Session, when the user runs `brood kill <id>`, then its process group gets
  `SIGTERM`, and the Session's exit shows in `brood sessions`.
- [ ] Given `--signal KILL`, when the user runs `brood kill <id>`, then the group gets `SIGKILL`.
  Given an unknown id or signal name, then `brood` fails and names it.
- [ ] Given `BROOD_DETACH_KEYS=ctrl-x,x`, when the user types Ctrl-X x in `brood shell`, then
  brood detaches with 0, and Ctrl-P reaches the shell.
- [ ] Given `--detach-keys ctrl-a,d`, then it wins over the variable. Given an unreadable value,
  then brood fails before it opens the Session.
- [ ] The UI's Sessions tab ends a Session by its button, and `docs/API.md` describes the endpoint.
- [ ] API-sessions-with-watchers, which the maintainer accepted on 2026-12-06, is accepted, its
  predecessor is superseded, and the citations move by the steps of `propose-adr` for a superseding
  ADR.

## Read first

- Touches: `crates/brood-proto/`, `crates/brood-server/src/sessions.rs`, `crates/brood-client/`,
  `crates/brood-cli/src/main.rs`, `crates/brood-cli/src/session.rs`, `crates/brood-api/src/lib.rs`,
  `crates/brood-api/web/`, `docs/API.md`, `README.md`, `docs/ARCHITECTURE.md`
- API-sessions-with-watchers §7, §9, §10.
- G-17 of the specification. Glossary: Session.
- Seam: the CLI's loops over an in-process server in `crates/brood-cli/src/session.rs`; the
  Sessions tests of `crates/brood-client/tests/sessions.rs`.

## Blocked by

- None (can start immediately), once the plan has merged.

## Mode

with the human: it changes the protocol in `brood-proto`, which OPS-agents-work-tickets-in-parallel
never works unattended.
