# Ticket: a container that mounts into the home does not start until rebuilt, and the host's `curl` comes from outside the home

## What to build

Two closing slices of SEC-home-mounted-by-named-folders.

- A container that exists, created before ticket 03 or by hand, may have a mount from the host
  that ticket 03 refuses. Every start of it, by `brood up` and the API, from any source, is
  refused before Brood starts it or runs anything in it. The message names each such mount and
  says that a rebuild applies the rule. A rebuild then makes a new container under ticket 03's
  rule.
- Brood takes the `curl` that loads the copies of Claude Code and `gh` only from a folder of
  `PATH` outside the home. Without one, the fallbacks of the copies hold.

A container from before that has `gh`'s login was created with an older Brood's mount of `gh`'s
whole folder. Brood tells that mount by its source, and refuses the start of such a container until
it is rebuilt, as for a mount of the home (SEC-home-mounted-by-named-folders §4, §5). So each such
Workspace is rebuilt once. The same holds for an older Brood's mount of Claude Code's whole folder;
ticket 13 refuses that one, once ticket 12 has made the new layout, so that no container Brood
creates meanwhile is refused.

## Acceptance criteria

- [ ] Given a stopped container that binds the home, when `brood up` starts it by its folder, by its
      Git URL, or the API starts it, then the start is refused before the engine starts it, and the
      message names the mount and `brood rebuild` (SEC-home-mounted-by-named-folders §5, §8).
- [ ] Given a container whose only mounts from the home are the Workspace folder and Brood's own
      mounts, when it starts, then it starts (SEC-home-mounted-by-named-folders §5).
- [ ] Given such a refused container, when it is rebuilt and its Definition no longer has the
      mount, then the new container starts; and where the Definition still has it, the rebuild is
      refused and the old container stays (SEC-home-mounted-by-named-folders §5, G-38).
- [ ] Given a `PATH` whose only `curl` lies in `~/bin` or `~/.local/bin`, when a copy is loaded,
      then no `curl` runs, and the cached copy, else the installer for Claude Code, else `gh`
      named missing, holds (SEC-home-mounted-by-named-folders §7).
- [ ] Given a `curl` in the home before one outside it on `PATH`, when a copy is loaded, then the
      one outside runs (SEC-home-mounted-by-named-folders §7).
- [ ] Given `HOME` unset or empty, when a copy is loaded, then no `curl` runs
      (SEC-home-mounted-by-named-folders §7).
- [ ] Given a container whose mounts hold a bind of the host's whole `gh` folder, as an older Brood
      made it, when it is started by any source, then it is refused before the engine starts it,
      naming the mount and `brood rebuild <name>`; its rebuild makes a container with `hosts.yml`
      alone, which starts (SEC-home-mounted-by-named-folders §4, §5).
- [ ] Given a container whose only mount of `gh` is the host's `hosts.yml` alone, when it starts,
      then it starts (SEC-home-mounted-by-named-folders §4).
- [ ] Each test carries `Verifies: SEC-home-mounted-by-named-folders`; the handbook's *Rebuild a
      Workspace* says that each Workspace from before is rebuilt once.

## Read first

- Touches: `crates/brood-core/src/workspace.rs` (start of an existing container),
  `crates/brood-core/src/rebuild.rs`, `crates/brood-core/src/host_copy.rs` (`Copies::of_host`),
  `crates/brood-api/src/lib.rs`, `docs/HANDBOOK.md` (*Rebuild a Workspace*), `docs/ARCHITECTURE.md`
  (step 2 of `brood up <folder>`, step 5 on the copies).
- SEC-home-mounted-by-named-folders §5, §7, §8;
  OPS-programs-brought-from-host-copies §6, §8, §9, §10; SEC-logins-given-from-host §5.
- Glossary: *Workspace*, *Definition*.
- Golden path:
  `a_container_whose_label_of_the_logins_brood_cannot_read_is_refused_from_every_source` and
  `a_container_that_reaches_host_ports_its_start_no_longer_allows_is_refused_per_source` in
  `workspace.rs`; the `Host` helper of the tests of `host_copy.rs`.
- Seam: unit tests of `brood-core` over the fake Backend, whose container records its mounts;
  `host_copy`'s own tests with a stand-in `PATH`.

## Blocked by

- docs/plan/home-gh-git/03-home-mounts-refused.md
- docs/plan/home-gh-git/06-gh-hosts-file-alone.md

## Mode

with the human: it decides which existing containers start, the ones with mounts of credentials
among them, and which `curl` loads a program that runs as root in each Workspace. Stop: when the
criteria pass, or after three failed attempts at one.
