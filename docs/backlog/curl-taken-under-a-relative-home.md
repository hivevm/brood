# A host's `curl` is taken under a relative HOME

**Observed:** on 2026-12-24, in the review of ticket 12 of the revision of 2026-12-23. Since
0.9.1, the code counts a `HOME` that is no absolute path as unset for the mounts from the host, as
[SEC-home-reached-by-named-folders §2](../adr/SEC-home-reached-by-named-folders.md) says. The copy
of the host's `curl` still filters only an unset or empty `HOME`
([SEC-home-reached-by-named-folders §7](../adr/SEC-home-reached-by-named-folders.md)).
`Copies::of_host` resolves a relative `HOME` against the current folder and takes the first
`curl` of `PATH` outside it, where an unset `HOME` takes none. Every mount from the host is
refused in that case, so a Workspace can hardly plant a `curl` in the home; the two rules still
say different things.

**Where:** `Copies::of_host` in `crates/brood-core/src/host_copy.rs`, beside `absolute_home` in
`crates/brood-core/src/home.rs`.

**Decided:** on 2026-12-24 the maintainer left it for the next normalization. The accepted
[SEC-home-reached-by-named-folders §7](../adr/SEC-home-reached-by-named-folders.md) says what the
code does, a relative `HOME` counting as set for the `curl`, so the fix needs a superseding ADR.

Drafted: 2026-12-24
