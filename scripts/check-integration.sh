#!/usr/bin/env bash
#
# Integration tests against a real container engine (OPS-rust-workspace-with-cargo §5,
# OPS-devcontainer-rust-without-engine §4).
#
# Builds the Brood Server for both musl targets with scripts/build-server.sh, and a server of
# another protocol version with its --protocol-mismatch. It points the tests at the two builds
# through BROOD_SERVER_DIR (OPS-server-binaries-beside-brood §2) and BROOD_MISMATCH_SERVER_DIR, and
# runs the tests marked #[ignore], all but the idle test of the Exec Tunnel:
#
#   cargo test --workspace --locked --no-fail-fast -- --ignored --skip idle_tunnel
#
# --no-fail-fast runs every test binary, so that a failure in one hides no failure in another
# until the next round of CI.
#
# With --idle it runs that test alone, which idles ten minutes (Q-3). The workflow idle-tunnel.yml
# runs it weekly; it needs no server of another protocol version.
#
# With --checklist it runs Q-4's checklist alone: a Workspace with a Feature, whose derived image
# keeps its base's config, and whose remote user writes into the folder as the host user; and a
# Brood Server that a detached exec starts and that outlives brood
# (API-server-relay-and-stop-byte §1); and a terminal and a process Session that outlive their
# client (API-sessions-resume-where-stopped); and an image built from a Dockerfile, from a folder
# and from a clone in the volume (ARC-images-built-from-dockerfile,
# SEC-url-sources-read-within-clone). Its output shows the checklist's lines. The workflows
# podman.yml and kiri.yml run it on rootful and rootless Podman and on Kiri, which DOCKER_HOST
# names (ARC-host-ids-under-every-engine §8); it needs no server of another protocol version.
#
# The Dev Container has no engine (OPS-devcontainer-rust-without-engine §3). Where `docker info`
# fails, the check passes and says it skipped, unless --require-engine is given, as the job
# 'integration' of checks.yml gives it.
#
# Usage:
#     scripts/check-integration.sh [--root <dir>] [--require-engine] [--idle | --checklist]
# Exit code 0 when the tests pass or are skipped, 1 when one fails or the engine is required and
# missing, and 2 on an argument it does not read or a root that is no directory.

set -uo pipefail
# shellcheck source-path=SCRIPTDIR source=lib/bash.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/bash.sh"
# shellcheck source-path=SCRIPTDIR source=lib/root.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/root.sh"
usage="scripts/check-integration.sh [--root <dir>] [--require-engine] [--idle | --checklist]"
enter_root "${BASH_SOURCE[0]}" "$usage" "$@"
set -- "${ARGS[@]}"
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
  cargo test -p brood-cli --test workspaces --test exec_tunnel --test git_sources --locked \
    --no-fail-fast -- --ignored --exact \
    a_derived_image_keeps_the_base_config_and_the_workspace_writes_as_the_host_user \
    a_dockerfile_is_built_once_and_its_workspace_runs_from_it \
    a_clone_in_the_volume_builds_its_dockerfile_from_its_own_context \
    the_server_outlives_brood_and_two_pings_reach_the_same_process \
    a_shell_runs_on_after_its_tunnel_ends_and_an_attach_finds_it \
    brood_exec_detaches_on_sigterm_and_brood_attach_collects_the_output_and_exit --nocapture \
    || { echo "Integration FAILED: Q-4's checklist against the engine DOCKER_HOST names [integration/checklist:failed]" >&2; exit 1; }
  echo "Integration: Q-4's checklist passed against the engine DOCKER_HOST names. [integration/checklist:passed]"
  exit 0
fi
bash scripts/build-server.sh --protocol-mismatch || server_failed --protocol-mismatch
BROOD_MISMATCH_SERVER_DIR="$ROOT/target/brood-server-mismatch"
export BROOD_MISMATCH_SERVER_DIR
cargo test --workspace --locked --no-fail-fast -- --ignored --skip idle_tunnel || { echo "Integration FAILED: cargo test -- --ignored [integration/tests:failed]" >&2; exit 1; }
echo "Integration: the tests against a real engine passed. [integration/check:passed]"
