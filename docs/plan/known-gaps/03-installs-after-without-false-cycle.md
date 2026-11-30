# Ticket: installsAfter refuses no order that the specification allows

## What to build

`installsAfter` waits for every Feature of a repository, so a mix with `dependsOn` can be refused as
a cycle though an order exists. The specification's rounds take `installsAfter` as a soft
dependency: it orders only Features that are present, and it never forms a cycle with a hard one.

Found in the hand-off of #20, under *Unsure*.

## Acceptance criteria

- [ ] Given Features A and B where A `dependsOn` B and B `installsAfter` A's repository, when the
  order is taken, then B installs before A and nothing is refused.
- [ ] Given a cycle of `dependsOn` alone, when the order is taken, then it is refused, naming its
  Features, as today.

## Read first

- Touches: `crates/brood-devcontainer/src/feature.rs`, `crates/brood-devcontainer/tests/features.rs`
- API-devcontainer-json-subset-with-features §13; the specification's install order:
  <https://containers.dev/implementors/features/#installation-order>.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the unit tests of `install_order` decide it;
- its scope is one function, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: where the specification's text leaves the case open, which is a decision for the
  maintainer, the session leaves its state here and hands off.
