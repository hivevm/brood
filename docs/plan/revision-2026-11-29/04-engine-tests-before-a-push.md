# Ticket: Decide how the engine tests run before a push

## What to build

A decision with the maintainer on whether someone must run the tests that need a container engine
before a push. `scripts/check-integration.sh`, which `scripts/check-all.sh` calls, runs them
wherever `docker info` answers, and skips them where it does not. Clause 3 of
OPS-devcontainer-rust-without-engine gives the Dev Container no engine, so a session there skips
them, and its clause 4 runs them in the job `integration`. The choices to weigh include:

- leaving it so, with the cost below named in the ADR's consequences;
- a duty to run `scripts/check-all.sh` on a host with an engine before a push of a change that
  reaches the engine, and who carries it;
- an engine reachable from the Dev Container under the conditions its *Out of scope* names, such
  as nested Podman without privileges, by a superseding ADR.

Found by the design revision of the spec nuc-definitions. The evidence: three faults showed only
in CI, each costing a round of CI:

- `brood forward <name>` answered 404 (pull request #20);
- the test of Brood's own repository ran in the user's home, not the Workspace's folder (#21);
- the same test compared a line that the terminal ended with CR LF (#21).

## Acceptance criteria

- [ ] Given the choices above, when the maintainer decides, then a `proposed` ADR records it
  through the `propose-adr` skill, or this ticket is closed with the reason it stays.

## Read first

- Touches: `.devcontainer/`, `scripts/check-integration.sh`, `docs/adr/`
- OPS-devcontainer-rust-without-engine; OPS-rust-workspace-with-cargo §5.

## Blocked by

- None (can start immediately)

## Mode

with the human: it takes a decision on the environment, and `docs/adr/` stays with the maintainer.
