# Ticket: The chat begins anew where its conversation is gone

## What to build

A chat whose kept conversation has no transcript in the Workspace begins a new conversation,
instead of starting `claude --resume <id>` that fails at once and for good. This holds for a prompt
and for Remote Control, also for a start with Remote Control. The line above the prompt says that
the earlier conversation was not found and a new one began.

## Acceptance criteria

- [ ] Given a chat kept with a conversation id that the Workspace's list of conversations does not
      name, when the user sends a prompt, then Claude Code starts without `--resume`, the prompt is
      answered, and the line above the prompt says that a new conversation began.
- [ ] Given the same chat, when Remote Control is switched on, or a start with Remote Control
      opens it, then Claude Code starts without `--resume` and Remote Control comes on.
- [ ] Given a chat whose list of conversations could not be read, when Claude Code answers
      `resume_target_not_found`, then the chat forgets the id and the next prompt starts a new
      conversation.
- [ ] Given a chat whose conversation still has its transcript, when the user sends a prompt, then
      Claude Code starts with `--resume <id>` as before.

## Read first

- Touches: `crates/brood-api/web/app.js`, `crates/brood-api/tests/page/mod.rs`
- The spec's *Implementation decisions*.
- API-chat-on-one-open-claude §5, §6, §10; API-conversations-listed-by-transcript.
- Golden path: `openClaude`, `askState`, and `noteLost` in the page; the seam is the chat's
  stand-in `speaking_with` in the page tests, which answers `--resume` of an unknown id as Claude
  Code 2.1.352 does (`No conversation found with session ID`, a `result` with
  `startup_failure_reason: resume_target_not_found`).

## Blocked by

- None (can start immediately)

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
