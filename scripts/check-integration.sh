#!/usr/bin/env bash
#
# Integration tests against a real container engine (OPS-rust-workspace-with-cargo §5,
# OPS-devcontainer-rust-without-engine §4).
#
# Builds the Brood Server for both musl targets with scripts/build-server.sh, and a server of
# another protocol version with its --protocol-mismatch. It points the tests at the two builds
# through BROOD_SERVER_DIR (OPS-server-binaries-beside-brood §2) and BROOD_MISMATCH_SERVER_DIR, and
# runs the tests marked #[ignore]:
#
#   cargo test --workspace --locked -- --ignored
#
# The Dev Container has no engine (OPS-devcontainer-rust-without-engine §3). Where `docker info`
# fails, the check passes and says it skipped, unless --require-engine is given, as the job
# 'integration' of checks.yml gives it.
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
bash scripts/build-server.sh --protocol-mismatch || server_failed --protocol-mismatch
BROOD_SERVER_DIR="$ROOT/target/brood-server"
BROOD_MISMATCH_SERVER_DIR="$ROOT/target/brood-server-mismatch"
export BROOD_SERVER_DIR BROOD_MISMATCH_SERVER_DIR
cargo test --workspace --locked -- --ignored || { echo "Integration FAILED: cargo test -- --ignored [integration/tests:failed]" >&2; exit 1; }
echo "Integration: the tests against a real engine passed. [integration/check:passed]"
