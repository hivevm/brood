# Ticket: one rule tells whether a container is a Git URL's, for a start, a rebuild, and the display

## What to build

Whether a Workspace's container is a Git URL's decides what its Definition reaches of the host
(SEC-host-access-asked-each-start). `brood-core` decides it in two places, by two rules:

- a start by folder, `container_of_clone` in `crates/brood-core/src/workspace.rs`: the label
  `brood.from-url` `true` is a Git URL's; no label, or an empty one, is a Git URL's only where
  Brood's record of clones holds the folder; any other value is a local folder's;
- a rebuild, `crates/brood-core/src/rebuild.rs`: `true` is a Git URL's; any other value is one where
  the folder is marked as Brood's clone or the record holds it; no label is one where the folder
  has a git remote, is marked, or is recorded.

So a container from before the label, whose clone has a remote but no record, is a local folder's
to a start by folder and a Git URL's to a rebuild. Both rules stand:
[SEC-host-access-asked-each-start §10](../../adr/SEC-host-access-asked-each-start.md) decides the
start's, and its *Alternatives considered* rejected the rebuild's rule for a start, since every
older local folder of a repository would be asked at each start. The maintainer kept both on
2026-12-22. The same fact then travels as `Plan.from_url`, `Plan.volume_clone`, and
`Rebuild.from_url`, and `display.rs` reads it once more.

The design revision of 2026-12-22 found this concept reworked after a release:

- b43ab2d closed a gap of 0.2.0 to 0.7.0: a start by folder of a Git URL's clone reached the host
  unasked. Its hand-off fd33ddb took three rounds with five must-fix findings, and its doubts name a
  label inherited from an image, containers from before 0.7.0, and a clone without a container
  after a failed rebuild.
- 5eddd37 and b21930f rework ea366b4. Hand-off c860c85, five rounds, disagrees: "the label
  `brood.from-url` could tell it".

One function of `brood-core` answers whether a container is a Git URL's, from its labels, the
folder, Brood's record, and whether a start or a rebuild asks. A start, a rebuild, and the display
ask it alone. The behaviour stays as it is; tests pin it before the move.

## Acceptance criteria

- [ ] Given a container without the label `brood.from-url` whose host folder has a git remote and no
      record, when the user starts it by its folder, then the start treats it as a local folder's,
      and when the user rebuilds it, then the rebuild treats it as a Git URL's. A test per path pins
      it before the change and passes after it.
- [ ] Given a container whose label `brood.from-url` reads `false` and whose folder is marked as
      Brood's clone, when the user starts it by its folder, then the start treats it as a local
      folder's, and when the user rebuilds it, then the rebuild treats it as a Git URL's, each
      pinned as above.
- [ ] Given a container labelled `true`, and one without the label whose clone Brood recorded, when
      the user starts either by its folder or rebuilds it, then both treat it as a Git URL's.
- [ ] Given the change, when `brood-core` is searched for reads of `FROM_URL_LABEL`, then only the
      one function reads it to decide where a source came from.

## Read first

- Touches: `crates/brood-core/src/workspace.rs` (`container_of_clone`, `plan_again`, `Plan`),
  `crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/display.rs`,
  `crates/brood-core/src/clones.rs`, `crates/brood-core/src/git.rs` (`host_clone_signs`),
  `crates/brood-cli/tests/git_sources.rs`
- `docs/adr/SEC-host-access-asked-each-start.md` (its *Consequences* on containers from before
  0.7.0), `docs/adr/SEC-logins-given-by-trusted-sources.md`
- `docs/CONVENTIONS.md`: "A start option or refusal has a test per source"

## Blocked by

- None (can start immediately)

## Mode

with the human: the move touches what reaches the host, and the engine tests that decide a rebuild
run in CI alone.
