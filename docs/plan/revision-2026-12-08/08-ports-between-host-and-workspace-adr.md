# Ticket: Accept or reject the proposed ADRs of the ports between host and Workspace

## What to build

The design revision of 2026-12-08 found accepted ADRs that the system contradicts. Four ADRs that
replace them stand proposed, and each binds the work that implements it:

- API-daemon-holds-ports-both-ways supersedes API-forwards-held-by-daemon and
  API-host-browser-opened-for-ports. The daemon holds every port between host and Workspace in
  both directions, and `brood forward --host-port` alone holds ports beside it.
- SEC-host-ports-refuse-the-engine supersedes SEC-host-ports-reachable-from-workspace. A host port
  where the container engine answers is refused, and so is a start that allows fewer host ports
  than the container's label `brood.host-ports`.
- API-server-relay-and-listen-ports supersedes API-server-relay-and-stop-byte. The Brood Server
  listens on the container's loopback only at the ports a client's `Listen` names.
- API-vscode-runs-with-aliases supersedes API-vscode-tasks-and-launch-run. It names VS Code's
  aliases, refuses an unclosed variable before a run, and waits for a compound's addresses only
  in `brood launch`.

The maintainer accepts or rejects each. What is left is that decision and its mechanics.

## Acceptance criteria

- [ ] Given each proposed ADR, when the maintainer decides it, then its status reads accepted or
  rejected, and its index row says the same.
- [ ] Given an accepted ADR, then each ADR its `Supersedes` names flips to superseded by it in the
  same change, and its index row moves to the table of superseded and rejected ADRs.
- [ ] Given an accepted ADR, then the markers and citations of the ADRs it supersedes move to it
  by a map, as section 5 of the skill `propose-adr` says. The map, written under `.scratch/`
  for the move:

  ```
  API-forwards-held-by-daemon             API-daemon-holds-ports-both-ways
  API-host-browser-opened-for-ports       API-daemon-holds-ports-both-ways
  API-host-browser-opened-for-ports§1     API-daemon-holds-ports-both-ways§13
  API-host-browser-opened-for-ports§2     API-daemon-holds-ports-both-ways§14
  API-host-browser-opened-for-ports§3     API-daemon-holds-ports-both-ways§15
  API-host-browser-opened-for-ports§4     API-daemon-holds-ports-both-ways§16
  SEC-host-ports-reachable-from-workspace SEC-host-ports-refuse-the-engine
  API-server-relay-and-stop-byte          API-server-relay-and-listen-ports
  API-vscode-tasks-and-launch-run         API-vscode-runs-with-aliases
  ```
- [ ] Given the accepted ADRs, then `scripts/check-all.sh` passes.

## Read first

- Touches: `docs/adr/`, and the files the maps move
- API-daemon-holds-ports-both-ways, SEC-host-ports-refuse-the-engine,
  API-server-relay-and-listen-ports, API-vscode-runs-with-aliases, and the ADRs each supersedes.
- The skill `propose-adr`, section 5.

## Blocked by

- None (can start immediately)

## Mode

with the human: an ADR is the human's to accept, and `docs/adr/` is kept with the maintainer.
