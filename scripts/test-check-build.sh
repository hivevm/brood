#!/usr/bin/env bash
#
# Self-test of scripts/check-build.sh.
# Verifies: OPS-rust-workspace-with-cargo
#
# Each case builds an empty directory under a temporary directory and a PATH whose cargo is a fake
# that records nothing and fails on the one command the case names. It runs the check against the
# directory and asserts the exit code and the key of the line that says why. The cases stand in
# scripts/fixtures/check-build.txt, which says its format: no workspace yet, the four commands
# passing, cargo missing, and each of the four commands failing (OPS-rust-workspace-with-cargo §3,
# §4).
#
# Inputs: scripts/check-build.sh scripts/lib/ scripts/fixtures/check-build.txt
#
# Usage:
#     scripts/test-check-build.sh
# Exit code 0 when every case passes, 1 otherwise.

set -uo pipefail

# shellcheck source-path=SCRIPTDIR source=lib/selftest.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/selftest.sh"
CHECK="$ROOT/scripts/check-build.sh"
TABLE="$ROOT/scripts/fixtures/check-build.txt"

# tools <dir> — a directory of links to the commands the check and its libraries call, with no
# cargo among them, so that a case controls the cargo the check finds.
tools() {
  local t
  mkdir -p "$1"
  for t in bash dirname env; do ln -s "$(command -v "$t")" "$1/$t"; done
}

n=0
while IFS= read -r line; do
  table_row "$line" '^(pass|fail) \| ' || continue
  IFS='|' read -r want field name tree <<< "$line"
  # A read with the default IFS trims the blanks around each field.
  read -r want <<< "$want"; read -r field <<< "$field"; read -r name <<< "$name"; read -r tree <<< "$tree"
  n=$((n + 1))
  d="$work/case-$n" bin="$work/bin-$n"
  mkdir -p "$d"
  tools "$bin"
  fail_on="" cargo=1
  if [[ "$tree" != - ]]; then
    IFS=';' read -r -a steps <<< "$tree"
    for step in "${steps[@]}"; do
      read -r step <<< "$step"
      case "$step" in
        workspace) printf '[workspace]\n' > "$d/Cargo.toml" ;;
        no-cargo) cargo=0 ;;
        fail\ *) fail_on="${step#fail }" ;;
        *) echo "fixture table: unknown step '$step' in case '$name'" >&2; exit 2 ;;
      esac
    done
  fi
  if ((cargo)); then
    # shellcheck disable=SC2016 # $1 is the fake cargo's own argument.
    printf '#!/usr/bin/env bash\n[[ "$1" == "%s" ]] && exit 1\nexit 0\n' "$fail_on" > "$bin/cargo"
    chmod +x "$bin/cargo"
  fi
  out="$(PATH="$bin" bash "$CHECK" --root "$d" 2>&1)"
  table_case "$name" "$want" "$field" "$?" "$out"
done < "$TABLE"

# shellcheck disable=SC2016 # $1 expands in the inner bash, not here.
check "the check refuses an argument it does not read" \
  bash -c '! bash "$1" --verbose >/dev/null 2>&1' _ "$CHECK"

summary "Build check self-test"
