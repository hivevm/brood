#!/usr/bin/env bash
#
# Integration tests against a real container engine (OPS-rust-workspace-checked-by-nuc §5,
# OPS-engine-checks-gate-each-engine §4).
#
# Builds the Brood Server for both musl targets with scripts/build-server.sh, and a server of
# another protocol version with its --protocol-mismatch. It points the tests at the two builds
# through BROOD_SERVER_DIR (OPS-release-is-one-static-archive §6) and BROOD_MISMATCH_SERVER_DIR,
# and runs the tests marked #[ignore], all but the idle test of the Exec Tunnel:
#
#   BROOD_EMBED_SERVER_DIR=target/brood-server \
#     cargo test --workspace --locked --no-fail-fast -- --ignored --skip idle_tunnel
#
# --no-fail-fast runs every test binary, so that a failure in one hides no failure in another
# until the next round of CI.
#
# The tests build brood with both servers embedded, as a release does, and BROOD_SERVER_DIR still
# wins at run time (OPS-release-is-one-static-archive §5, §6). So the ignored unit test of place.rs
# finds both embedded with no directory beside them.
#
# With --idle it runs that test alone, which idles ten minutes (Q-3). The workflow idle-tunnel.yml
# runs it weekly; it needs no server of another protocol version.
#
# With --checklist it runs Q-4's checklist alone: a Workspace with a Feature, whose derived image
# keeps its base's config, and whose remote user writes into the folder as the host user; and a
# Brood Server that a detached exec starts and that outlives brood
# (API-server-relay-and-listen-ports §1); and a terminal and a process Session that outlive their
# client (API-sessions-resume-where-stopped); and an image built from a Dockerfile, from a folder
# and from a clone in the volume (ARC-images-built-from-dockerfile,
# SEC-url-sources-read-within-clone); and a rebuild of both, with the cache and without
# (API-workspace-rebuilt-from-its-definition); and a rebuild of a clone in a host folder, whose old
# container is removed while it is paused (SEC-host-access-asked-each-start); and a tmpfs whose
# flags say whether a program runs from it (API-run-args-named-or-refused); and git's configuration,
# which Brood writes into a volume through the engine and a user of another UID reads
# (SEC-git-config-in-a-volume); and a mount whose source is `..` after a link into the home, which
# binds no folder of the home (SEC-home-via-workspace-and-logins §2). Its output shows the
# checklist's lines. The jobs podman and kiri of checks.yml run it on rootful and rootless Podman
# and on Kiri, which DOCKER_HOST names (OPS-engine-checks-gate-each-engine §9); it needs no server
# of another protocol version.
#
# The checklist's last step reads the security options of 'docker info', as brood-core's Backend
# reads them (SEC-selinux-off-and-no-relabel §1). Docker names them in .SecurityOptions, where one
# is name=selinux, with or without options after a comma. Podman's 'docker' names them in
# .Host.Security.SELinuxEnabled, as true or false. Each engine's CLI fails the other's template, so
# the step reads both. Where either names SELinux, the step starts a Workspace from a host folder
# and writes into the bound folder; a container that binds the folder without label=disable must
# fail to write. Where none is, the step says it skipped. No runner of checks.yml enforces SELinux
# today, so the step runs where the maintainer runs the checklist on such a host.
#
# The Dev Container has no engine (OPS-engine-checks-gate-each-engine §3). Where `docker info`
# fails, the check passes and says it skipped, unless --require-engine is given, as the job
# 'integration' of checks.yml gives it.
#
# BROOD_INTEGRATION=<options> holds options as well, read before those of the command line. The gate
# step of a CI job sets it in its env:, and nuc gate hands it on
# (OPS-engine-checks-gate-each-engine §10).
#
# Usage:
#     scripts/check-integration.sh [--root <dir>] [--require-engine] [--idle | --checklist]
# Exit code 0 when the tests pass or are skipped, 1 when one fails or the engine is required and
# missing, and 2 on an argument it does not read or a root that is no directory.

set -uo pipefail
# shellcheck source-path=SCRIPTDIR source=../.agents/lib/bash.sh
source "$(dirname "${BASH_SOURCE[0]}")/../.agents/lib/bash.sh"
# shellcheck source-path=SCRIPTDIR source=../.agents/lib/root.sh
source "$(dirname "${BASH_SOURCE[0]}")/../.agents/lib/root.sh"
usage="scripts/check-integration.sh [--root <dir>] [--require-engine] [--idle | --checklist]"
enter_root "${BASH_SOURCE[0]}" "$usage" "$@"
read -r -a env_options <<< "${BROOD_INTEGRATION-}"
set -- "${env_options[@]}" "${ARGS[@]}"
require_engine=0 idle=0 checklist=0
while [[ "${1-}" == --require-engine || "${1-}" == --idle || "${1-}" == --checklist ]]; do
  [[ "$1" == --require-engine ]] && require_engine=1
  [[ "$1" == --idle ]] && idle=1
  [[ "$1" == --checklist ]] && checklist=1
  shift
done
rest_args "${BASH_SOURCE[0]}" "$usage" 0 "$@"

if ! docker info >/dev/null 2>&1; then
  if ((require_engine)); then
    echo "Integration FAILED: no container engine answers 'docker info', and --require-engine is set. [integration/engine:missing]" >&2
    exit 1
  fi
  echo "Integration: skipped, no container engine answers 'docker info' (the Dev Container has none). [integration/engine:skipped]"
  exit 0
fi

# server_failed [option] — name the build of scripts/build-server.sh that failed, and stop.
server_failed() {
  echo "Integration FAILED: scripts/build-server.sh${1:+ $1} did not build the Brood Server. [integration/server:failed]" >&2
  exit 1
}
bash scripts/build-server.sh || server_failed
BROOD_SERVER_DIR="$ROOT/target/brood-server"
export BROOD_SERVER_DIR
if ((idle)); then
  cargo test -p brood-cli --test idle_tunnel --locked -- --ignored \
    || { echo "Integration FAILED: the idle test of the Exec Tunnel [integration/idle:failed]" >&2; exit 1; }
  echo "Integration: the Exec Tunnel carried a call after its idle period. [integration/idle:passed]"
  exit 0
fi
if ((checklist)); then
  cargo test -p brood-cli --test workspaces --test exec_tunnel --test git_sources --test claude --locked \
    --no-fail-fast -- --ignored --exact \
    a_derived_image_keeps_the_base_config_and_the_workspace_writes_as_the_host_user \
    the_remote_user_runs_a_program_from_a_tmpfs_as_its_flags_say \
    a_mount_of_dots_after_a_link_into_the_home_never_binds_the_home \
    a_dockerfile_is_built_once_and_its_workspace_runs_from_it \
    a_rebuild_replaces_the_container_with_the_cache_and_without \
    a_clone_in_the_volume_builds_its_dockerfile_from_its_own_context \
    a_clone_in_a_host_folder_stays_a_git_urls_through_a_rebuild \
    a_user_of_another_uid_reads_gits_volume_which_none_writes_and_brood_rm_removes \
    the_server_outlives_brood_and_two_pings_reach_the_same_process \
    a_shell_runs_on_after_its_tunnel_ends_and_an_attach_finds_it \
    brood_exec_detaches_on_sigterm_and_brood_attach_collects_the_output_and_exit --nocapture \
    || { echo "Integration FAILED: Q-4's checklist against the engine DOCKER_HOST names [integration/checklist:failed]" >&2; exit 1; }
  selinux=0
  while IFS= read -r option; do
    [[ "${option%%,*}" == name=selinux ]] && selinux=1
  done < <(docker info --format '{{range .SecurityOptions}}{{println .}}{{end}}' 2>/dev/null)
  [[ "$(docker info --format '{{.Host.Security.SELinuxEnabled}}' 2>/dev/null)" == true ]] && selinux=1
  if ((selinux)); then
    cargo test -p brood-cli --test workspaces --locked -- --ignored --exact \
      a_workspace_writes_into_its_host_folder_under_selinux --nocapture \
      || { echo "Integration FAILED: a Workspace did not write into its host folder where the engine enforces SELinux [integration/selinux:failed]" >&2; exit 1; }
    echo "Integration: a Workspace wrote into its host folder where the engine enforces SELinux. [integration/selinux:passed]"
  else
    echo "Integration: skipped the host folder under SELinux, the engine names no SELinux. [integration/selinux:skipped]"
  fi
  echo "Integration: Q-4's checklist passed against the engine DOCKER_HOST names. [integration/checklist:passed]"
  exit 0
fi
bash scripts/build-server.sh --protocol-mismatch || server_failed --protocol-mismatch
BROOD_MISMATCH_SERVER_DIR="$ROOT/target/brood-server-mismatch"
export BROOD_MISMATCH_SERVER_DIR
BROOD_EMBED_SERVER_DIR="$BROOD_SERVER_DIR" \
  cargo test --workspace --locked --no-fail-fast -- --ignored --skip idle_tunnel || { echo "Integration FAILED: cargo test -- --ignored [integration/tests:failed]" >&2; exit 1; }
echo "Integration: the tests against a real engine passed. [integration/check:passed]"
