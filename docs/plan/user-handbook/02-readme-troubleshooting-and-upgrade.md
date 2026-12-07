# Ticket: The README points at the handbook, which gains troubleshooting and upgrades

## What to build

The handbook's chapters on refusals and on upgrades, and a README that serves both readers. The
README keeps the overview, a short installation, one example, the link to the handbook, and *Build,
Test & Run*. Its *Usage* moves into the handbook, and its *Getting Started* parts into using
Brood and developing it. The template's comments left in its sections go.

## Acceptance criteria

- [ ] Given a refusal of `brood up` a user meets often, when the user looks it up in the handbook,
      then the chapter names its cause and its remedy. These include a property outside the
      subset, BuildKit's syntax, a name another source holds, a Server of another protocol, and
      the rights of a bound folder.
- [ ] Given a Workspace of an older version, when a user follows the chapter on upgrades, then the
      new `brood` replaces the old one, and `brood restart-server` moves each running Workspace to
      the new Brood Server.
- [ ] Given the README, when a user opens it, then *Getting Started* says in its first lines which
      part is for using and which for developing Brood, and *Usage* links the handbook.
- [ ] Given the README and the handbook, when the same behaviour is described, then it is
      described in the handbook alone.
- [ ] Given a host with an engine, when the maintainer walks the handbook's installation and first
      Workspace, then a checklist in the pull request records each step as it went.

## Read first

- Touches: `README.md`, `docs/HANDBOOK.md`
- NUC-documents-are-fixed §8: the README holds no mechanics; *Build, Test & Run* is the one source
  of the build commands the rule file names.
- The refusals: `crates/brood-core/src/workspace.rs` and `crates/brood-devcontainer/src/lib.rs`,
  read for their messages.

## Blocked by

- docs/plan/user-handbook/01-handbook-and-its-check.md

## Mode

with the human: which refusals are common, and the walk on a host with an engine, need the
maintainer.
