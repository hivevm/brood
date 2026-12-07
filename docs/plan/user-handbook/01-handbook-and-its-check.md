# Ticket: The handbook from installation to the first Workspace, and its check

## What to build

`docs/HANDBOOK.md` with every chapter of the spec, written from the README's *Usage* and the
behaviour on `main`. This ticket fills the chapters on installation and the engine, the first
Workspace, agentic work, Git URLs and logins, the table of `devcontainer.json`, and the web UI.
A test of `brood-cli` fails where a subcommand or an interpreted property is missing from it.
`CONTRIBUTING.md` names the file in its Project Layout.

## Acceptance criteria

- [ ] Given a host with Docker or rootless Podman and the release archive, when a user follows the
      chapter on installation, then `brood --version` and `brood ping` of a running container
      work. The chapter names how rootless Podman's socket is enabled and reached through
      `DOCKER_HOST`.
- [ ] Given the handbook, when a user follows the chapter on agentic work, then it walks from
      `brood up` through `brood claude`, `brood claude -p`, `brood sessions`, and `brood attach`
      to `brood rm`, with several Workspaces and `brood use`.
- [ ] Given the chapter on Git URLs, when a user reads it, then it says what a URL's Definition
      may not do on the host, and what `--allow-host-command` and `--share-logins` allow.
- [ ] Given the table of `devcontainer.json`, when a property is interpreted, accepted and not
      acted on, or ignored by `brood-devcontainer`, then the table names it so.
- [ ] Given a subcommand of `brood`, or a property of `brood-devcontainer`'s lists, missing from
      the handbook, when the tests run, then a test fails naming it.
- [ ] Given the handbook, when `scripts/check-docs.sh` runs, then it passes, and the handbook
      points at `AGENTS.md` and holds no rule.

## Read first

- Touches: `docs/HANDBOOK.md`, `crates/brood-cli/tests/`, `CONTRIBUTING.md`
- `README.md` *Usage*, the source of most of the text; `docs/API.md` for the web UI's API.
- NUC-documents-are-fixed §7 and §8: what a further document may hold.
- Golden path of the check: `crates/brood-api/tests/phases.rs`.
- `crates/brood-devcontainer/src/lib.rs`: `SUBSET`, `NOT_ACTED_ON`, `IGNORED`.
- The ADR on the logins as `main` holds it, and the README's text on them.

## Blocked by

- None (can start immediately)

## Mode

with the human: a test decides that each command and property is named, but not that the text is
right or helps a newcomer. The maintainer reads the chapters in the review.
