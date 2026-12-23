# Ticket: two starts that install the same Features' image take turns on the host

## What to build

The image a start derives from its Features carries a tag that hashes all it holds
([ARC-features-fetched-and-committed §5](../../adr/ARC-features-fetched-and-committed.md)). Two
starts of the same base, users, host IDs, and Features both miss the tag, both install every
Feature, and both commit the same tag. The engine refuses the second commit, or refuses the tag
while the first commit still writes it.

The work since 2026-12-22 met this three times, each in CI's job `integration`, where the engine
tests start Workspaces in parallel:

- run 51352465076: the second commit failed with `AlreadyExists`; 2a6039c4 takes the image that
  stands;
- 82e5a61e keeps the commit's error where the lookup fails too (review round 6 of #113);
- run 51369326009, after the hand-off of #113: Docker refused the tag while the other commit wrote
  it, and the image was not there yet; 815dfef3 looks for it up to 120 times, half a second apart,
  in `install` of `crates/brood-core/src/features.rs`.

Each fix answered one more interleaving, two of them after a red CI, and the third is a poll of up
to a minute that no test outside the fake decides. Brood already serialises its host processes by
a lock file where they share state: `settings::lock` and the lock of `host_copy`. A lock per tag
under Brood's folder of state, held from the lookup of the tag to the commit, makes the second
start of this host user find the tag and install nothing. Whether the look-for stays as a fallback
for starts of another user or another host on the same engine is the human's to decide.

## Acceptance criteria

- [ ] Given two starts in one process or two of the same host user whose Features hash to one tag,
      when both run at once against the fake engine, then one installs and commits, the other waits
      and then starts from the tag with no install, decided by a test.
- [ ] Given a start that holds the lock and fails, when it ends, then the lock is released and the
      other start installs, decided by a test.
- [ ] Given the human's decision on the look-for, when the ticket closes, then the loop of
      `COMMITTED_LOOKS` is gone, or its comment names the case the lock does not cover.
- [ ] Given the engine tests of `crates/brood-cli/tests/`, when CI runs them in parallel, then no
      start fails at the commit of the Features' image.

## Read first

- Touches: `crates/brood-core/src/features.rs` (`install`, `COMMITTED_LOOKS`),
  `crates/brood-core/src/fake.rs` (`commit_fails`), `crates/brood-core/src/settings.rs` (`lock`),
  `crates/brood-core/src/host_copy.rs` (`lock`)
- `docs/adr/ARC-features-fetched-and-committed.md`, its clauses 5 and 6
- `docs/CONVENTIONS.md`: "Engine tests share one engine"

## Blocked by

- None (can start immediately)

## Mode

with the human: whether the look-for of the engine stays beside the lock is a choice of what a
start of another user may meet, and only CI's engines show the interleavings.
