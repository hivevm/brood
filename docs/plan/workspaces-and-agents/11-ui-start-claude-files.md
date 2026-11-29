# Ticket: The web UI starts Workspaces, runs Claude Code, and shows the files

## What to build

The API of `brood serve` grows by three parts, each documented in `docs/API.md`, and the web UI
uses them:

- start a local folder or a Git URL as a Workspace, with the host folder of `--into` as an option,
  showing the progress and the reason of a refusal;
- start Claude Code in the selected Workspace, interactively in its terminal, or headless with a
  prompt, showing the result and Claude Code's status;
- browse the selected Workspace's files read-only: list a folder, and open a file as text.

## Acceptance criteria

- [ ] Given the open UI, when the user starts a Git URL, then the Workspace appears in the list
  and runs; a URL that does not clone shows git's reason.
- [ ] Given a Workspace with Claude Code installed, when the user runs a prompt from the UI, then
  the UI shows the headless result and Claude Code's exit status.
- [ ] Given a Workspace with Claude Code installed, when the user starts Claude Code
  interactively, then it opens in the Workspace's terminal and takes input.
- [ ] Given the selected Workspace, when the user opens its folder and a file in it, then the UI
  lists the folder and shows the file's text.
- [ ] Given `brood serve`, when a client calls each new endpoint without the UI, then it gets what
  `docs/API.md` describes.

Tested by: tests of the serving crate call the new endpoints in process against a fake Backend;
an integration test starts a Workspace and runs a stub of `claude` through the API against a real
container.

## Read first

- Touches: the serving crate of ticket 09, the web UI, `docs/API.md`
- G-4, G-7, G-8, and G-12 of the specification.
- The ADR API-ui-through-local-http-api.

## Blocked by

- docs/plan/workspaces-and-agents/09-ui-first-view.md

## Mode

with the human: the API exposes the start of Workspaces and the shared logins through a port of
the host.
