# Ticket: accept or reject API-host-folder-reads-bounded, and cite it

## What to build

The human reads the proposed API-host-folder-reads-bounded and accepts or rejects it. It records
the bound of 10 seconds of a read of a host folder, one budget of it per start, and the cap of 16
reads per process, as the maintainer decided them for patch 0.10.2, and the listing's `504` for
the cap. On acceptance, the same change:

- adds the ADR to the `Verifies:` markers of the tests its *Enforcement* names, beside
  API-host-folders-listed-by-name where a test decides the listing too;
- corrects the comments that say no ADR decides the bound of a start, such as at `PATIENCE` in
  `crates/brood-core/src/bounded.rs`, and the sentence of `docs/ARCHITECTURE.md` on the module
  `bounded` that says so.

The human decides with it whether API-host-folders-listed-by-name gets a successor of its own.
Its *Enforcement* still calls the `504` not mechanically decidable and says that the repository
runs no test in a browser, while tests now decide both. The proposal leaves that ADR in force and
names the alternative.

This ticket is made from the backlog entries "No ADR decides a start's 10 second bound" and "The
listing's `504` for the cap is in no ADR", which the commit that filed it deleted.

## Acceptance criteria

- [ ] Given the proposed ADR, when the human decides, then its status line reads accepted or
      rejected, and its index row follows.
- [ ] Given the acceptance, when the change lands, then each test the *Enforcement* names cites the
      ADR, and `scripts/check-all.sh` passes.
- [ ] Given the acceptance, when a reader looks for the ADR of a start's bound, then no comment and
      no sentence of `docs/ARCHITECTURE.md` says that none decides it.

## Read first

- Touches: `docs/adr/API-host-folder-reads-bounded.md`, `docs/adr/README.md`,
  `crates/brood-core/src/bounded.rs`, `crates/brood-core/src/workspace.rs`,
  `crates/brood-core/src/rebuild.rs`, `crates/brood-api/src/host_folders.rs`,
  `crates/brood-api/tests/api.rs`, `docs/ARCHITECTURE.md`
- API-host-folders-listed-by-name §5 and its *Enforcement*

## Blocked by

- None (can start immediately)

## Mode

with the human: only the human accepts an ADR.
