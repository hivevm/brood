# Spec: A handbook for the users of Brood

## Problem

Someone who wants to run agents in Dev Containers with Brood finds no guide to it. The README
starts with how to develop Brood itself: VS Code, its Dev Container, and the git hooks. How a
user installs `brood`, readies Docker or rootless Podman for it, and starts a first Workspace is
spread over a dense reference. That reference names each command and links an ADR for each rule.
No passage walks through the agentic work Brood is for: several Workspaces side by side, Claude
Code in each, Sessions left and attached again. Nothing says what to do when `brood up` refuses
a Definition. Nothing says how to move to a newer version. The latest release, 0.1.0, lacks most
of what the README describes.

## Solution

A user reads one handbook, `docs/HANDBOOK.md`, from installation to daily work:

- installing a release, and readying Docker or rootless Podman;
- the first Workspace from a folder and from a Git URL;
- agentic work with Claude Code: interactive and headless, Sessions, several Workspaces;
- what a Git URL may do on the host, the logins included;
- what of `devcontainer.json` Brood interprets, as a table;
- the web UI and its local API;
- what to do when `brood up` refuses, and how to move to a newer version.

The README keeps the overview, a short installation, one example, and a link to the handbook.
Its *Getting Started* parts into using Brood and developing it. A check fails where a command of
`brood` or an interpreted property of `devcontainer.json` is missing from the handbook. A release
0.2.0 ships the version the handbook describes.

## Existing behaviour

- The README's *Usage* describes every command, and its *Build, Test & Run* holds the
  build, test, lint, and release commands, which the rule file names as their one source. That
  section stays in the README.
- `docs/API.md` describes the local API; a test checks that it names every phase. It stays the
  API's reference, and the handbook links it.
- The documents and their roles are fixed: a further document holds no rule and points at the
  rule file (NUC-documents-are-fixed §7). The Project Layout block of `CONTRIBUTING.md` names
  every file under `docs/`.
- Nothing of Brood's behaviour changes.

## Goals served

No criterion asks for a handbook. It makes the goals G-1 to G-23 reachable for a user who did not
build Brood, and states where Q-4's portability stands today.

## User stories

1. As a developer new to Brood, I want to install it and ready my engine by following steps, so
   that my first `brood up` works.
2. As a user of rootless Podman, I want to know how `brood` reaches its socket, so that I need not
   guess `DOCKER_HOST`.
3. As a user, I want a walk from `brood up` through `brood claude -p` to `brood rm`, so that I see
   the agentic work as one flow.
4. As a user of several Workspaces, I want to know how to choose one, leave Sessions running, and
   find them again, so that agents work in parallel.
5. As a user who starts a repository by its URL, I want to know what it may do on my host and how
   to share my logins with it, so that I decide with knowledge.
6. As a user whose `brood up` was refused, I want the common refusals with their remedy, so that I
   fix my Definition or my host.
7. As a user, I want a table of the properties of `devcontainer.json` Brood interprets, accepts, or
   refuses, so that I check my Definition before I start it.
8. As a user of an older version, I want the steps of an upgrade, Brood Servers in running
   Workspaces included.
9. As a maintainer, I want a check to fail where the handbook misses a command or a property, so
   that it does not go stale.
10. As a reader of the README, I want to see at once whether a part is for using or for developing
    Brood.

## Implementation decisions

- The handbook is one file, `docs/HANDBOOK.md`, a further document of NUC-documents-are-fixed §7.
  It points at the rule file and holds no rule. It links ADRs for the reasons, and does not need
  them to be read.
- The README's *Usage* moves into the handbook. The README keeps the overview, a short
  installation, one example, and the link. *Build, Test & Run* stays.
- The check is a test of `brood-cli`. It reads each subcommand from the CLI's own definition, and
  each property from the lists of `brood-devcontainer`: the subset, the properties not acted on,
  and the ignored ones. Each must stand in the handbook.
- The release 0.2.0 follows the steps of *Releases of Brood* in `CONTRIBUTING.md`; the maintainer
  starts it.

## Testing decisions

- The check copies the test of the phases in `brood-api`'s tests, which reads the keys from the
  source and looks for each in `docs/API.md` and the UI.
- `scripts/check-docs.sh` checks the links, the width of the prose, and the Project Layout.
- A walk of the handbook's steps on a host with an engine is the demo of ticket 02. A checklist in
  its pull request records it.

## Out of scope

- A manual page or a site built from the handbook.
- A translation.
- Packages for a distribution, a Homebrew formula, or a binary for macOS.
- A switch for the logins in the web UI.

## ADR impact

Bound: NUC-documents-are-fixed (the handbook is a further document; the README holds no
mechanics), NUC-releases-are-semver-tags and OPS-releases-on-version-path-tags (ticket 03), and the
ADRs of the behaviour the handbook describes. No new ADR: the handbook decides nothing.
