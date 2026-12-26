# A refused start leaves a login's empty file where its variable resolves

**Observed:** on 2026-12-26, in the second review of ticket 13 of one-place-per-concept. A start
makes the logins' folders and files before the check before the create judges the container's
mounts. Under `--logins host:gh`, a missing `hosts.yml` is made empty, with mode 0600, where the
kernel resolves `GH_CONFIG_DIR`. A start the check then refuses leaves that file behind, in the
home where the variable leads there through a link. Nothing is read or bound.

**Where:** `make_login_folders` and `create` in `crates/brood-core/src/workspace.rs`,
`mount_rules::new_container` in `crates/brood-core/src/mount_rules.rs`;
SEC-host-paths-as-kernel-resolves §4.

**Decided:** on 2026-12-26 the maintainer chose to leave the order as it is, since only an empty
file of mode 0600 is made. Take it up with the next change to the order of `create`'s steps: the
check before the create would run before the logins' files are made.

Drafted: 2026-12-26
