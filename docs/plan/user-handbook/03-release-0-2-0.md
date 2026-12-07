# Ticket: Release 0.2.0, the version the handbook describes

## What to build

The version moves to 0.2.0, and the maintainer starts the workflow `Release`. The handbook's
installation names the archive of 0.2.0.

## Acceptance criteria

- [ ] Given `main` with the handbook, when the version under `[workspace.package]` moves to 0.2.0
      with its `Cargo.lock`, then the build checks pass.
- [ ] Given that change merged, when the maintainer runs the workflow `Release` with 0.2.0, then
      the tag `v0.2.0`, its GitHub Release, the archive, and `SHA256SUMS` exist.
- [ ] Given the release, when a user follows the handbook's installation with its archive, then
      `brood --version` prints 0.2.0.

## Read first

- Touches: `Cargo.toml`, `Cargo.lock`, `docs/HANDBOOK.md`, `README.md`
- `CONTRIBUTING.md` *Releases of Brood*; OPS-releases-by-manual-workflow;
  NUC-releases-are-semver-tags §3 for the version.

## Blocked by

- docs/plan/user-handbook/02-readme-troubleshooting-and-upgrade.md

## Mode

with the human: the maintainer picks the version and starts the release.
