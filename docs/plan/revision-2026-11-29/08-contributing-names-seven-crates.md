# Ticket: The project layout of CONTRIBUTING.md names the seven crates

## What to build

The *Project Layout* of `CONTRIBUTING.md` says `crates/` holds "the five crates: brood-proto,
-server, -core, -client, -cli". ARC-crates-with-local-api decides seven: `brood-devcontainer` and
`brood-api` are missing. The line names the seven, or points at that ADR in place of a list that
goes stale.

Found by the design revision of the spec nuc-definitions, which reads the mechanics of
`CONTRIBUTING.md` against the tree.

## Acceptance criteria

- [ ] Given the layout, when
  `for c in crates/*/; do grep -qw "$(basename "$c")" CONTRIBUTING.md || echo "$c"; done` runs,
  then it prints nothing; or the line names ARC-crates-with-local-api in place of a list, and
  `grep -c 'five crates' CONTRIBUTING.md` prints 0.
- [ ] Given the change, when `scripts/check-docs.sh` runs, then it is green.

## Read first

- Touches: `CONTRIBUTING.md`
- ARC-crates-with-local-api §1.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the two commands above and `scripts/check-docs.sh` decide it;
- one line of one file, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session
  claims it only while fewer than two tickets worked by an agent are open;
- the review notices a wrong list;
- the stop: where the layout's format is held by a check that refuses the change, the session
  hands off.
