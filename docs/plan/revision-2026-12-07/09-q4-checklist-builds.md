# Ticket: Q-4's checklist builds a Dockerfile, from a folder and from a clone

## What to build

Q-4's checklist runs a few engine tests against Podman, rootful and rootless, in the workflow
`podman.yml`. None of them builds a Dockerfile. The build tells a symbolic link in a clone by
the engine's stat, where Podman names a link target for every path; the second review of #39
found that from Podman's source, and no engine has run it. A Dockerfile build through Podman's
compatible API has not run either.

The checklist adds the engine tests of a Dockerfile built from a folder, and of one built from a
clone in the volume.

## Acceptance criteria

- [ ] Given the checklist, when it runs, then it runs
  `a_dockerfile_is_built_once_and_its_workspace_runs_from_it` of `workspaces.rs` and
  `a_clone_in_the_volume_builds_its_dockerfile_from_its_own_context` of `git_sources.rs`.
- [ ] Given rootful and rootless Podman in `podman.yml`, then both pass, or the failure is filed
  as a ticket of its own with the engine's message.
- [ ] Given the self-test of the integration check, then it knows the new test binary.

## Read first

- Touches: `scripts/check-integration.sh`, `scripts/test-check-integration.sh`,
  `.github/workflows/podman.yml`
- OPS-engine-tests-in-ci-alone; ARC-host-ids-under-every-engine §8; Q-4 of the specification.
- Golden path: the `--checklist` branch of `scripts/check-integration.sh`.
- Seam: the workflow `podman.yml` on the pull request.

## Blocked by

- None (can start immediately)

## Mode

with the human: the checklist runs in CI alone, so only a push decides it, and a failure on
Podman may need a change of the build the maintainer weighs.
