#!/usr/bin/env bash
# The conditions run in an inner bash, which expands their arguments.
# shellcheck disable=SC2016
#
# Self-test of .github/scripts/check-action-refs.sh.
# Verifies: SEC-actions-pinned-checked-by-adapter NUC-checks-run-by-nuc
#
# Each case writes a fixture root with workflows and a Dependabot configuration, and runs the
# check against it: major tags and a release workflow pinned by SHA pass; a SHA outside the
# release workflow, a major tag inside it, and a root without the Dependabot entry fail; a root
# without a release workflow passes on its tags alone; without nuc on the PATH the check exits 2.
#
# Inputs: .github/scripts/check-action-refs.sh scripts/lib/ nuc.toml
#
# Usage:
#     .github/scripts/test-check-action-refs.sh
# Exit code 0 when every case passes, 1 otherwise.

set -uo pipefail

# shellcheck source-path=SCRIPTDIR source=../../scripts/lib/selftest.sh
source "$(dirname "${BASH_SOURCE[0]}")/../../scripts/lib/selftest.sh"
CHECK="$ROOT/.github/scripts/check-action-refs.sh"
SHA="3d3c42e5aac5ba805825da76410c181273ba90b1"

# root <dir> <checks ref> <release ref or -> <dependabot: yes|no> [<release comment>]
root() {
  local comment="${5-# v7.0.1}"
  mkdir -p "$1/.github/workflows" || exit 1
  printf 'jobs:\n  a:\n    steps:\n      - uses: actions/checkout@%s\n' "$2" > "$1/.github/workflows/checks.yml"
  if [[ "$3" != - ]]; then
    printf 'jobs:\n  r:\n    steps:\n      - uses: actions/checkout@%s %s\n' "$3" "$comment" > "$1/.github/workflows/release.yml"
  fi
  if [[ "$4" == yes ]]; then
    printf 'version: 2\nupdates:\n  - package-ecosystem: github-actions\n    directory: /\n' > "$1/.github/dependabot.yml"
  fi
}

# case <name> <want: pass|fail> <checks ref> <release ref or -> <dependabot> [<release comment>]
case_() {
  local d="$work/$RANDOM$RANDOM" failed_before="$failed"
  root "$d" "$3" "$4" "$5" "${6-# v7.0.1}"
  local out
  # The check runs in the machine's git configuration, as the gate runs it: nuc refuses to sense
  # where the environment hides a setting its own git reader sees, such as the git-lfs filter of
  # a runner's system configuration. The settings this library counts need no unset, since the
  # bash floor the check sources drops GIT_CONFIG_COUNT. The check commits nothing, so it borrows
  # no identity.
  out="$(env -u GIT_CONFIG_GLOBAL -u GIT_CONFIG_NOSYSTEM bash "$CHECK" --root "$d" 2>&1)"
  local code=$?
  if [[ "$2" == pass ]]; then
    check "$1" bash -c '[[ $1 -eq 0 && "$2" == *"action-refs/check:passed"* ]]' _ "$code" "$out"
  else
    check "$1" bash -c '[[ $1 -eq 1 && "$2" == *"action-refs/check:failed"* ]]' _ "$code" "$out"
  fi
  # A failed case shows what the check printed, and its exit code, so that CI names the cause.
  ((failed == failed_before)) || printf '    exit %s: %s\n' "$code" "${out//$'\n'/$'\n'    }" >&2
}

case_ "major tags, and the release workflow by SHA, pass" pass v7 "$SHA" yes
case_ "a SHA outside the release workflow fails" fail "$SHA" "$SHA" yes
case_ "a major tag in the release workflow fails" fail v7 v7 yes
case_ "major tags without the Dependabot entry fail" fail v7 "$SHA" no
case_ "a root without a release workflow passes on its tags" pass v7 - yes
case_ "a SHA without its release comment fails" fail v7 "$SHA" yes ""
case_ "a SHA with another comment fails" fail v7 "$SHA" yes "# pinned"

# Without a nuc that reads the temporary roots, the check fails with 2, not as a mixed form would.
d="$work/no-nuc"
root "$d" v7 "$SHA" yes
nobin="$work/no-nuc-bin"
mkdir -p "$nobin"
for tool in bash git grep mkdir mktemp printf cp rm sed dirname; do
  p="$(command -v "$tool")" && ln -s "$p" "$nobin/$tool"
done
check "without nuc the check exits 2" \
  bash -c 'PATH="$1" bash "$2" --root "$3" >/dev/null 2>&1; [[ $? -eq 2 ]]' _ "$nobin" "$CHECK" "$d"

check "the check refuses an argument it does not read" \
  bash -c '! bash "$1" --verbose >/dev/null 2>&1' _ "$CHECK"

summary "Action references check self-test"
