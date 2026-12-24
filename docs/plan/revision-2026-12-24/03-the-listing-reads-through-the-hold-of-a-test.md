# Ticket: the listing of the host's folders reads as the preview does, and the count leaves the interface

## What to build

The listing of the host's folders reads its folder through `bounded::within_of`, with a count it
takes as a parameter, so that its test can fill a count of its own. The start preview and a start
read through `within_folder` and `Budget`, which a test holds by `bounded::hold`. So `bounded`
offers two seams for one need, and `within_of`, `Pending`, and `PENDING` are public, hidden from
the documentation, for one test. Any caller in production may read outside the process's count.

The listing reads through `within_folder`, as the preview does, and its test of the cap holds the
folder it lists and fills the hold's own count. `within_of`, `Pending`, and `PENDING` then leave
the public interface of brood-core, and `listed` takes no count.

Evidence: the second review of patch 0.10.2, tickets 03 to 06, finding R4 (a public `within_of`
lets a caller read outside the count); the first review's findings 1 and 6 (a `read_folder` left
without a caller, a wrapper kept for one test) on the same interface.

## Acceptance criteria

- [ ] Given a folder a test holds, when the listing of the host's folders lists it, then the read
      is given up under the hold's bound and answered with `504`.
- [ ] Given a hold whose count holds 16 given-up reads, when the listing lists the held folder,
      then it is answered with `504` at once, with the words of `bounded::full`.
- [ ] Given brood-core, when `cargo doc` and the callers of the workspace build, then `within_of`,
      `Pending`, and `PENDING` are not public, and `scripts/check-all.sh` passes.

## Read first

- Touches: `crates/brood-core/src/bounded.rs`, `crates/brood-api/src/host_folders.rs`,
  `crates/brood-api/src/disks.rs`
- `docs/adr/API-host-folder-reads-bounded.md`, clause 6, where it is accepted;
  API-host-folders-listed-by-name §5

## Blocked by

- docs/plan/revision-2026-12-24/01-accept-the-bound-of-folder-reads.md

## Mode

with the human: the seam's form, a function hidden from the documentation and not a Cargo
feature, was the maintainer's choice in patch 0.10.2, and this ticket narrows it.
