# Ticket: The chat begins anew where its conversation is gone

## What to build

A chat whose kept conversation has no transcript in the Workspace begins a new conversation, instead
of starting `claude --resume <id>` that fails at once and for good. This holds for a prompt and for
Remote Control, also for a start with Remote Control. The line above the prompt says: "The earlier
conversation was not found; a new one began." The chat keeps its model, effort, and mode.

## Acceptance criteria

- [ ] Given a chat kept with a conversation id that the Workspace's list of conversations does not
      name, when the user sends a prompt, then Claude Code starts without `--resume`, the prompt is
      answered, the line above the prompt says "The earlier conversation was not found; a new one
      began.", and the model, effort, and mode chosen stay.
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
- Golden path: `openClaude`, `askState`, and `noteLost` in the page. The seam is the chat's
  stand-in `speaking_with` in the page tests, which takes any id today. The ticket teaches it to
  answer `--resume` of an id it has no transcript for as Claude Code 2.1.352 did when probed on
  2026-12-24 with `claude --resume <unknown id> -p --output-format stream-json --verbose
  --input-format stream-json`: it prints
  `No conversation found with session ID: <id>` to stderr, writes a `result` line with
  `"subtype":"error_during_execution"` and `"startup_failure_reason":"resume_target_not_found"`,
  and ends. The case of a list that cannot be read needs a way for the test to fail that list;
  the ticket finds or builds one.

## Blocked by

- None (can start immediately)

## Mode

with the human: the maintainer chose to give each push and pull request by hand.
