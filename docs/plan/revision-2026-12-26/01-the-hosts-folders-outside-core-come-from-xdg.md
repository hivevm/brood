# Ticket: the host's folders of `brood-api` and `brood-cli` come from `xdg` too

## What to build

SEC-host-paths-as-kernel-resolves §2 says Brood finds a folder of the host from `HOME` or an XDG
variable only where it names an absolute path, and counts a relative or empty one as unset.
`brood-core` works that rule out once, in `crates/brood-core/src/xdg.rs`. Two callers outside it
still write the rule themselves:

- `dir_of` in `crates/brood-cli/src/daemon.rs` reads `XDG_RUNTIME_DIR` and filters it by
  `is_absolute`, beside `xdg::runtime`;
- `list` in `crates/brood-api/src/host_folders.rs` reads `HOME`, drops an empty one, and refuses a
  relative one by a test of its own.

Each takes its folder from `xdg` instead, so a later change to the rule is made once. A structural
test finds `HOME` and the XDG variables tested for being absolute or empty in no source of
`brood-core`, `brood-api`, and `brood-cli` but `xdg.rs`, beside the test that holds `canonicalize`
to `paths.rs`.

The maintainer decided on 2026-12-26, in the design revision, that the list answers an empty and a
relative `HOME` alike. Both get `404` in the words of `xdg::missing`, where a relative one got
`400` before. No test pins either answer today, and `docs/API.md` documents neither.

Evidence: review round 1 of ticket 11 of one-place-per-concept was not accepted on its findings 2
and 3: `display.rs` and `daemon.rs` read `XDG_RUNTIME_DIR` outside `xdg`. The maintainer decided to
fix the code. `display.rs` now reads through `xdg::runtime`, while `daemon.rs` got a second copy of
the absolute rule. No test sees a copy outside `brood-core`.

## Acceptance criteria

- [ ] Given a relative or empty `XDG_RUNTIME_DIR`, when the daemon finds its folder, then it takes
      `/tmp/brood-<uid>` as today, through `xdg::runtime`.
- [ ] Given a relative or empty `HOME` and no `path`, when `GET /api/v1/host/folders` answers, then
      it answers `404` with the words `xdg` gives for a missing `HOME`.
- [ ] Given the sources of `brood-core`, `brood-api`, and `brood-cli`, when the structural test
      reads them, then none but `xdg.rs` and test code tests `HOME` or an `XDG_` variable for being
      absolute or empty; a source may read the variables and pass them to `xdg`, as
      `workspace::current_file` and `mount_rules::variables` do.

## Read first

- Touches: `crates/brood-cli/src/daemon.rs`, `crates/brood-api/src/host_folders.rs`,
  `crates/brood-core/src/xdg.rs`
- SEC-host-paths-as-kernel-resolves §2 and its *Enforcement*; the tests of `xdg.rs`

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the existing tests of the daemon's folder and of the host folders' list, a new API test of an
  empty and a relative `HOME`, and the new structural test decide the criteria;
- the scope is the two callers and the structural test, and a wrong result costs one revert;
- it touches nothing the harness ADR keeps with the human (OPS-agents-work-tickets-in-parallel §6),
  and it is one ticket under its cap of two open at once (OPS-agents-work-tickets-in-parallel §5);
- a wrong result shows as a failed test of the daemon or of the API; the old tests passing
  unchanged prove it right;
- the stop: where `xdg` cannot give what one caller needs without a new parameter, the session
  leaves its state here and hands off.
