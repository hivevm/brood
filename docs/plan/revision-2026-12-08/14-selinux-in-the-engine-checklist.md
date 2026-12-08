# Ticket: The engine checklist binds a host folder where SELinux is enforced

## What to build

The denials of #55 on Fedora were found by a user: the CI runners of `podman` do not enforce
SELinux, so no engine test saw a host folder bound without `label=disable`.

The checklist of `scripts/check-integration.sh` starts a Workspace from a host folder and writes
to it, and a CI job runs it on an engine that enforces SELinux, where one can be had.

## Acceptance criteria

- [ ] Given an engine that enforces SELinux, when the checklist runs, then it writes to a bound host
  folder and passes.
- [ ] Given a container started without `label=disable`, then the same step fails.

## Read first

- Touches: `scripts/check-integration.sh`, `.github/workflows/checks.yml`
- SEC-selinux-off-for-host-paths, OPS-engine-tests-only-in-ci.

## Blocked by

- None (can start immediately)

## Mode

with the human: a runner that enforces SELinux is the maintainer's to provide, and a required
check is a repository setting.
