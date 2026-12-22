# A Git URL's mount of another clone passes unchecked with the host's logins

**Observed:** on 2026-12-22, ticket 03 of home-gh-git made every mount of the home refused,
whatever the logins (SEC-home-mounted-by-named-folders §1). `reaches_clones` in
`crates/brood-core/src/workspace.rs` still skips its check where the choice is `host`, for the
reason "the host's logins give the whole home already". That reason no longer holds. A clone that
lies in the home is refused by the home's rule now. A folder of clones outside the home, such as
one `start.cloneInto` names under `/srv`, is not checked with the host's logins. The test
`a_git_urls_definition_mounts_no_other_clone` pins that skip.

**Where:** `reaches_clones` in `crates/brood-core/src/workspace.rs`, and the same exception for a
mount that holds the home in `refuse_copy` in `crates/brood-core/src/claude.rs`. The maintainer
decides whether the check of other clones holds for every choice of logins. That would change
what the test checks.

Drafted: 2026-12-22
