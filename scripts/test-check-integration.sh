#!/usr/bin/env bash
#
# Self-test of scripts/check-integration.sh.
# Verifies: OPS-rust-workspace-checked-by-nuc OPS-engine-checks-gate-each-engine
# Verifies: SEC-selinux-off-and-no-relabel OPS-release-is-one-static-archive
#
# Each case builds a directory under a temporary directory with a fake scripts/build-server.sh, and
# a PATH whose cargo and docker are fakes. It runs the check against the directory and asserts the
# exit code and the key of the line that says why. The cases stand in
# scripts/fixtures/check-integration.txt, which says its format: no engine, with and without
# --require-engine (OPS-engine-checks-gate-each-engine §3, §4, §10); the server failing to build;
# the ignored tests passing and failing (OPS-rust-workspace-checked-by-nuc §5); and --idle, which
# runs the idle test alone where the default run skips it; the default run builds the tests with the
# servers embedded (OPS-release-is-one-static-archive §5); and --checklist, which runs Q-4's
# checklist alone, and the test that writes into a bound host folder where the fake 'docker info'
# names SELinux, in Docker's form or in Podman's (SEC-selinux-off-and-no-relabel §1). The fake cargo
# fails on arguments that do not say which of the runs it is.
#
# Inputs: scripts/check-integration.sh scripts/lib/ .agents/lib/ scripts/fixtures/check-integration.txt
#
# Usage:
#     scripts/test-check-integration.sh
# Exit code 0 when every case passes, 1 otherwise.

set -uo pipefail

# shellcheck source-path=SCRIPTDIR source=lib/selftest.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/selftest.sh"
CHECK="$ROOT/scripts/check-integration.sh"
TABLE="$ROOT/scripts/fixtures/check-integration.txt"
# A job of CI sets it for the check, and this self-test runs in the same job.
unset BROOD_INTEGRATION

n=0
while IFS= read -r line; do
  table_row "$line" '^(pass|fail) \| ' || continue
  IFS='|' read -r want field name tree <<< "$line"
  # A read with the default IFS trims the blanks around each field.
  read -r want <<< "$want"; read -r field <<< "$field"; read -r name <<< "$name"; read -r tree <<< "$tree"
  n=$((n + 1))
  d="$work/case-$n" bin="$work/bin-$n"
  mkdir -p "$d/scripts" "$bin"
  for t in bash dirname env; do ln -s "$(command -v "$t")" "$bin/$t"; done
  engine=1 server=0 mismatch=0 tests=0 idle=0 checklist=0 folder=0 options='' podman='' env_options='' args=()
  if [[ "$tree" != - ]]; then
    IFS=';' read -r -a steps <<< "$tree"
    for step in "${steps[@]}"; do
      read -r step <<< "$step"
      case "$step" in
        engine) engine=0 ;;
        require-engine) args+=(--require-engine) ;;
        server-fails) server=1 ;;
        mismatch-fails) mismatch=1 ;;
        tests-fail) tests=1 ;;
        idle) idle=1 args+=(--idle) ;;
        checklist) checklist=1 args+=(--checklist) ;;
        env-checklist) checklist=1 env_options='--require-engine --checklist' ;;
        selinux) options=$'name=seccomp,profile=default\nname=selinux\n' ;;
        other-options) options=$'name=seccomp,profile=default\nname=selinuxish\n' ;;
        podman-selinux) podman=true ;;
        podman-no-selinux) podman=false ;;
        host-folder-fails) folder=1 ;;
        *) echo "fixture table: unknown step '$step' in case '$name'" >&2; exit 2 ;;
      esac
    done
  fi
  # The fake 'docker info' answers Docker's template of the security options, or Podman's of
  # SELinux, and fails the other engine's template, as each engine's CLI does.
  if [[ -n "$podman" ]]; then options='' docker_exit=125 podman_exit=0
  else docker_exit=$engine podman_exit=125; fi
  # shellcheck disable=SC2016 # $* is the fake script's own arguments.
  printf '#!/usr/bin/env bash\n[[ "$*" == *SecurityOptions* ]] && { printf %%s %q; exit %s; }\n[[ "$*" == *SELinuxEnabled* ]] && { printf %%s %q; exit %s; }\nexit %s\n' \
    "$options" "$docker_exit" "$podman" "$podman_exit" "$engine" > "$bin/docker"
  chmod +x "$bin/docker"
  # shellcheck disable=SC2016 # $* is the fake script's own arguments.
  if ((idle)); then want_args='*"--test idle_tunnel"*"--ignored"*'
  elif ((checklist)); then want_args='*"--test workspaces"*"--test git_sources"*"--no-fail-fast"*"--ignored --exact a_derived_image_"*"a_clone_in_the_volume_builds_"*'
  else want_args='*"--no-fail-fast -- --ignored --skip idle_tunnel"*'; fi
  folder_args='*"--test workspaces --locked -- --ignored --exact a_workspace_writes_into_its_host_folder_under_selinux"*'
  # The ignored tests build brood with the servers embedded (OPS-release-is-one-static-archive §5).
  # shellcheck disable=SC2016 # $* and the variable are the fake script's own.
  printf '#!/usr/bin/env bash\n[[ "$*" == %s ]] && exit %s\n[[ "$*" == %s ]] || exit 9\n[[ "$*" != *"--skip idle_tunnel"* || "$BROOD_EMBED_SERVER_DIR" == */target/brood-server ]] || exit 7\nexit %s\n' \
    "$folder_args" "$folder" "$want_args" "$tests" > "$bin/cargo"
  chmod +x "$bin/cargo"
  # shellcheck disable=SC2016 # $1 is the fake script's own argument.
  printf '#!/usr/bin/env bash\n[[ "$1" == --protocol-mismatch ]] && exit %s\nexit %s\n' \
    "$mismatch" "$server" > "$d/scripts/build-server.sh"
  out="$(BROOD_INTEGRATION="$env_options" PATH="$bin" bash "$CHECK" --root "$d" "${args[@]}" 2>&1)"
  table_case "$name" "$want" "$field" "$?" "$out"
done < "$TABLE"

# shellcheck disable=SC2016 # $1 expands in the inner bash, not here.
check "the check refuses a word of BROOD_INTEGRATION it does not read" \
  bash -c 'BROOD_INTEGRATION=--verbose bash "$1" >/dev/null 2>&1; test "$?" -eq 2' _ "$CHECK"
# shellcheck disable=SC2016 # $1 expands in the inner bash, not here.
check "the check refuses an argument it does not read" \
  bash -c '! bash "$1" --verbose >/dev/null 2>&1' _ "$CHECK"

summary "Integration check self-test"
