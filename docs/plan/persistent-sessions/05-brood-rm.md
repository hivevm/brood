# Ticket: brood rm removes a Workspace's container and keeps its clone

## What to build

`brood rm <name> [--force]` removes the container of a Workspace through the Backend, with every
Session in it. The clone in `dc-projects`, a host folder, and the derived images stay. Where
Sessions run, `brood rm` lists them and asks on a terminal. Without a terminal it refuses unless
`--force` is given. The local API offers the removal with the same rule, the confirmation as a
parameter, and the web UI offers a button that asks first. A removed current Workspace is no
longer current.

## Acceptance criteria

- [ ] Given a Workspace started from a Git URL, when the user runs `brood rm <name>`, then its
  container is gone, `brood ls` no longer lists it, and its folder in `dc-projects` remains.
- [ ] Given that removal, when the user runs `brood up <git-url>` again, then the Workspace starts
  from the kept clone without a new clone.
- [ ] Given a Workspace with a running Session and no terminal on `brood`'s input, when the user
  runs `brood rm <name>`, then `brood` refuses, lists the Sessions, and names `--force`.
- [ ] Given the same Workspace, when the user runs `brood rm <name> --force`, then the container
  is removed.
- [ ] Given the current Workspace, when it is removed, then commands without a name report that no
  Workspace is current.
- [ ] Given an unknown name, when the user runs `brood rm`, then `brood` fails and names it, and
  removes nothing.
- [ ] The API's removal refuses a Workspace with running Sessions without its confirmation
  parameter, and `docs/API.md` describes the endpoint.

## Read first

- Touches: `crates/brood-core/src/workspace.rs`, `crates/brood-core/src/lib.rs`,
  `crates/brood-core/src/fake.rs`, `crates/brood-cli/src/main.rs`,
  `crates/brood-cli/tests/workspaces.rs`, `crates/brood-api/src/lib.rs`,
  `crates/brood-api/web/`, `docs/API.md`, `README.md`, `docs/ARCHITECTURE.md`
- ARC-workspaces-recorded-as-container-labels, ARC-git-urls-cloned-by-helper,
  API-ui-through-local-http-api.
- G-16 of the specification. Glossary: Workspace, Session.
- *How it runs*, `brood up <git-url>`, in `docs/ARCHITECTURE.md`, for where the clone lies.
- Seam: the fake Backend for the core; an `#[ignore]` integration test in
  `crates/brood-cli/tests/workspaces.rs`.

## Blocked by

- docs/plan/persistent-sessions/02-terminal-sessions.md

## Mode

with the human: it removes containers on the developer's engine and adds a button to the UI,
whose confirmation is judged by eye.
