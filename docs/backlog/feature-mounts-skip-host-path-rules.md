# A Feature's volume with an absolute source skips the rules of host paths

**Observed:** on 2026-12-22, the whole-branch review of home-gh-git found that
`crates/brood-devcontainer/src/feature.rs` refuses a Feature's mount of the kind `bind` alone. A
Feature's `type=volume` mount with an absolute source passes, though `host_path` counts it as a
mount from the host (SEC-logins-given-from-host §4). It is merged at the create, after
`home::refuse` judged the Definition alone. So no rule of the home, the engine's socket, or
`host_access` judges it. On Podman such a volume of `/home` mounts the home; only the refusal of an
existing container (SEC-home-mounted-by-named-folders §5) catches it, at its next start. The *Out
of scope* of SEC-home-mounted-by-named-folders rests on "a Feature's mounts, whose binds of a host
path are refused already". The gap predates the branch.

**Where:** the refusal of a Feature's mount in `crates/brood-devcontainer/src/feature.rs`, which
would refuse each mount whose `host_path` is some.

Drafted: 2026-12-22
