# Template release v0.15.0 and nuc 0.13.0 are not taken up yet

**Observed:** on 2026-12-26, when Brood took up v0.14.4 and v0.14.5 with nuc 0.11.0 (#144). NUC
v0.15.0 removes `scripts/`: nuc 0.12.0 or later runs every check, sensor, and self-test itself
(`nuc gate`, `nuc check`, `nuc sense`), and a project's own checks move to `[[check]]` tables in
`nuc.toml`. nuc 0.13.0 adds `not_gates` and closes two gaps found when derived projects took
v0.15.0 up.

**Where:** `scripts/` as a whole, Brood's own `scripts/check-integration.sh` and the jobs
integration, podman, and kiri of `.github/workflows/checks.yml` (`CHECK_ALL_JOBS`), the
`# Not a gate:` lines of `scripts/check-all.sh` for `release.yml` and `idle-tunnel.yml`, which
become `not_gates` of nuc 0.13.0, `nuc.toml`, `.githooks/`, the nuc Feature's pin in
`.devcontainer/devcontainer-lock.json`, the skills and guides that name the runner;
NUC-checks-are-bash, NUC-host-is-an-adapter, NUC-releases-are-semver-tags §6.

**Decided:** on 2026-12-26 the maintainer chose to wait: the plan one-place-per-concept runs on
`feat/one-place-per-concept`, whose tickets and checks name `scripts/check-all.sh`, and
NUC-checks-are-bash still names the bash runner until its successor lands in a later release.
Once that branch is on `main`, take up v0.15.0 and any later release by the steps of their
notes, in a pull request of its own, with nuc 0.13.0 or later.

Drafted: 2026-12-26
