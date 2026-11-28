#!/usr/bin/env bash
#
# Build, lint, and test of the Cargo workspace (OPS-rust-workspace-with-cargo §3, §4).
#
# Runs the commands the README's "Build, Test & Run" names, in this order, and stops at the first
# that fails:
#
#   cargo fmt --all --check
#   cargo clippy --workspace --all-targets --locked -- -D warnings
#   cargo build --workspace --locked
#   cargo test --workspace --locked
#
# The tests that need a container engine are marked #[ignore] and run in scripts/check-integration.sh
# (OPS-rust-workspace-with-cargo §5). A tree without Cargo.toml has no workspace yet: the check
# passes and says so. Cargo writes only under target/, which no other check reads, so
# scripts/check-all.sh may run this beside the others.
#
# Usage:
#     scripts/check-build.sh [--root <dir>]
# Exit code 0 when every command passes, 1 when one fails, and 2 on an argument it does not read
# or a root that is no directory.

set -uo pipefail
# shellcheck source-path=SCRIPTDIR source=lib/bash.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/bash.sh"
# shellcheck source-path=SCRIPTDIR source=lib/root.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/root.sh"
usage="scripts/check-build.sh [--root <dir>]"
enter_root "${BASH_SOURCE[0]}" "$usage" "$@"
set -- "${ARGS[@]}"
rest_args "${BASH_SOURCE[0]}" "$usage" 0 "$@"

if [[ ! -f Cargo.toml ]]; then
  echo "Build: no Cargo.toml, so no workspace to build yet. [build/workspace:absent]"
  exit 0
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "Build FAILED: cargo is not on the PATH; install rustup, which reads rust-toolchain.toml. [build/cargo:missing]" >&2
  exit 1
fi

# step <reason> <command...> — run one command; on failure name it and stop.
step() {
  local reason="$1"
  shift
  echo "Build: $*"
  "$@" || { echo "Build FAILED: $* [build/$reason:failed]" >&2; exit 1; }
}

step format cargo fmt --all --check
step lint cargo clippy --workspace --all-targets --locked -- -D warnings
step compile cargo build --workspace --locked
step tests cargo test --workspace --locked
echo "Build: format, lint, build, and tests passed. [build/check:passed]"
