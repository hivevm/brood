#!/usr/bin/env bash
#
# Self-test of scripts/lib/selftest.sh, this project's copy of the template's library of v0.14.5:
# a self-test reads neither the machine's git configuration nor an identity from the environment.
#
# Each case runs a fixture in an inner bash that sources the library, with an identity set where
# the machine would set it: in a global git configuration, or in git's identity variables. The
# fixture's commit fails as it would on a runner without an identity. The cases came from
# scripts/test-git-hooks.sh, which left with the template's scripts in v0.15.0.
#
# Verifies: NUC-checks-run-by-nuc
# Inputs: scripts/lib/selftest.sh .agents/lib/
#
# Usage:
#     scripts/test-selftest-lib.sh
# Exit code 0 when every case passes, 1 otherwise.

set -uo pipefail

# shellcheck source-path=SCRIPTDIR source=lib/selftest.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/selftest.sh"
lib="$ROOT/scripts/lib/selftest.sh"

# A host whose git configuration holds an identity, as the Dev Container's does, lends it to no
# self-test: a fixture that commits without an identity of its own fails there as on a runner.
printf '[user]\n\tname = host\n\temail = host@example.invalid\n' > "$work/identity.gitconfig"
# shellcheck disable=SC2016 # expanded by the inner shell
bare="$(GIT_CONFIG_GLOBAL="$work/identity.gitconfig" bash -c 'source "$1"; f="$work/f"
  git init -q "$f" && git -C "$f" commit -q --allow-empty -m a && echo committed' _ "$lib" 2>&1)"
check "a fixture that commits without an identity of its own fails as on a runner" \
  grep -q "identity unknown" <<< "$bare"
# Nor does the environment lend one: git reads an identity from EMAIL and the GIT_AUTHOR_ and
# GIT_COMMITTER_ variables, and guesses one where none is given.
# shellcheck disable=SC2016 # expanded by the inner shell
bare="$(EMAIL=host@example.invalid GIT_AUTHOR_NAME=host GIT_COMMITTER_NAME=host \
  bash -c 'source "$1"; f="$work/f"
  git init -q "$f" && git -C "$f" commit -q --allow-empty -m a && echo committed' _ "$lib" 2>&1)"
check "a fixture that commits with an identity only in the environment fails as on a runner" \
  grep -q "identity unknown" <<< "$bare"
[[ "$bare" != *committed* ]] || printf '    %s\n' "$bare" >&2

summary "Self-test library self-test"
