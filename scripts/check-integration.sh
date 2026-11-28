#!/usr/bin/env bash
#
# Integration tests against a real container engine (OPS-rust-workspace-with-cargo §5,
# OPS-devcontainer-rust-without-engine §4).
#
# Builds the Brood Server for both musl targets with scripts/build-server.sh, points the tests at
# that build through BROOD_SERVER_DIR (OPS-server-binaries-beside-brood §2), and runs the tests
# marked #[ignore]:
#
#   cargo test --workspace --locked -- --ignored
#
# The Dev Container has no engine (OPS-devcontainer-rust-without-engine §3). Where `docker info`
# fails, the check passes and says it skipped, unless --require-engine is given, as the job
# 'integration' of checks.yml gives it. A tree without Cargo.toml has no workspace yet: the
# check passes and says so.
#
# Usage:
#     scripts/check-integration.sh [--root <dir>] [--require-engine]
# Exit code 0 when the tests pass or are skipped, 1 when one fails or the engine is required and
# missing, and 2 on an argument it does not read or a root that is no directory.

set -uo pipefail
# shellcheck source-path=SCRIPTDIR source=lib/bash.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/bash.sh"
# shellcheck source-path=SCRIPTDIR source=lib/root.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/root.sh"
usage="scripts/check-integration.sh [--root <dir>] [--require-engine]"
enter_root "${BASH_SOURCE[0]}" "$usage" "$@"
set -- "${ARGS[@]}"
require_engine=0
if [[ "${1-}" == --require-engine ]]; then
  require_engine=1
  shift
fi
rest_args "${BASH_SOURCE[0]}" "$usage" 0 "$@"

if [[ ! -f Cargo.toml ]]; then
  echo "Integration: no Cargo.toml, so no workspace to test yet. [integration/workspace:absent]"
  exit 0
fi
if ! docker info >/dev/null 2>&1; then
  if ((require_engine)); then
    echo "Integration FAILED: no container engine answers 'docker info', and --require-engine is set. [integration/engine:missing]" >&2
    exit 1
  fi
  echo "Integration: skipped, no container engine answers 'docker info' (the Dev Container has none). [integration/engine:skipped]"
  exit 0
fi

bash scripts/build-server.sh || { echo "Integration FAILED: scripts/build-server.sh did not build the Brood Server. [integration/server:failed]" >&2; exit 1; }
BROOD_SERVER_DIR="$ROOT/target/brood-server"
export BROOD_SERVER_DIR
cargo test --workspace --locked -- --ignored || { echo "Integration FAILED: cargo test -- --ignored [integration/tests:failed]" >&2; exit 1; }
echo "Integration: the tests against a real engine passed. [integration/check:passed]"
