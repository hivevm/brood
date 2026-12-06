# Ticket: A Feature's install.sh sees the containerEnv of the Features before it, in file order

## What to build

Each `install.sh` runs with the environment the derived image will carry, which holds the
`containerEnv` of every Feature, also of those installed after it. Within one Feature, the variables
of `containerEnv` are substituted in the order of their names, not as the file writes them, so a
variable that names one written before it may see it empty. The specification of Features sets each
Feature's `containerEnv` as an `ENV` in the order installed, and `ENV` substitutes in file order.

Found in the hand-off of the tickets 02 to 04 of nuc-definitions (#20), under *Unsure*.

## Acceptance criteria

- [ ] Given two Features where the second's `containerEnv` sets `B`, when the first's `install.sh`
  runs, then it does not see `B`; the second's does.
- [ ] Given one Feature whose `containerEnv` writes `A` before `PATH=${A}/bin:${PATH}`, when the
  image is derived, then `PATH` holds the value of `A`, as the file writes them.
- [ ] Given the tests of `features.rs` on the fake Backend, when they run, then each passes, changed
  only where it asserted the old order, with the reason in the hand-off.

## Read first

- Touches: `crates/brood-core/src/features.rs`, `crates/brood-devcontainer/src/feature.rs`
- ARC-features-fetched-and-committed §6, §7; API-devcontainer-json-subset-with-features §11.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the tests above decide it on the fake Backend;
- its scope is the environment of the install script and the image, and a wrong result costs one
  revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: where the JSON parser cannot keep the file's order without a new dependency feature, or
  a test outside `features.rs` has to change, the session leaves its state here and hands off.
