# Ticket: Options equal to a Feature's defaults name the same Feature as no options

## What to build

The same digest with the same options is one Feature. `{}` and `{"version": "latest"}` count as two,
though the second only repeats the default, so the Feature installs twice and the tag differs. The
identity should compare the option variables `install.sh` receives, the defaults included.

Found in the hand-off of #20, under *Unsure*.

## Acceptance criteria

- [ ] Given a definition that names a Feature with `{}` and a dependency that names it with its
  default options, when `brood up` derives the image, then the Feature installs once.
- [ ] Given two definitions that differ only by `{}` and the default options, when each is derived,
  then both get the same tag.

## Read first

- Touches: `crates/brood-core/src/features.rs`, `crates/brood-devcontainer/src/feature.rs`
- API-devcontainer-json-subset-with-features §8, §12; ARC-features-fetched-and-committed §5.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the tests above decide it on the fake Backend;
- its scope is the identity of a Feature, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: where the identity needs the metadata before the digest is known, which changes the
  order of the fetch, the session leaves its state here and hands off.
