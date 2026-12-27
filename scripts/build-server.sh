#!/usr/bin/env bash
#
# Builds the Brood Server: static release binaries for musl, linked by the rust-lld of the pinned
# toolchain (OPS-release-is-one-static-archive §3).
#
# Without an option it builds both targets into the server directory brood looks in through
# BROOD_SERVER_DIR, and that a release build embeds through BROOD_EMBED_SERVER_DIR
# (OPS-release-is-one-static-archive §5, §6):
#
#   target/brood-server/x86_64-unknown-linux-musl/brood-server
#   target/brood-server/aarch64-unknown-linux-musl/brood-server
#
# With --protocol-mismatch it builds, for the target of this machine only, a server that speaks
# another protocol version, the feature protocol-mismatch, into target/brood-server-mismatch/,
# for the integration test of the Handshake (API-server-relay-and-listen-ports §8).
#
# Usage:
#     scripts/build-server.sh [--root <dir>] [--protocol-mismatch]
# Exit code 0 when every binary built, 1 when one did not, and 2 on an argument it does not read
# or a root that is no directory.

set -uo pipefail
# shellcheck source-path=SCRIPTDIR source=../.agents/lib/bash.sh
source "$(dirname "${BASH_SOURCE[0]}")/../.agents/lib/bash.sh"
# shellcheck source-path=SCRIPTDIR source=../.agents/lib/root.sh
source "$(dirname "${BASH_SOURCE[0]}")/../.agents/lib/root.sh"
usage="scripts/build-server.sh [--root <dir>] [--protocol-mismatch]"
enter_root "${BASH_SOURCE[0]}" "$usage" "$@"
set -- "${ARGS[@]}"
mismatch=0
if [[ "${1-}" == --protocol-mismatch ]]; then
  mismatch=1
  shift
fi
rest_args "${BASH_SOURCE[0]}" "$usage" 0 "$@"

targets=(x86_64-unknown-linux-musl aarch64-unknown-linux-musl)
out="target/brood-server"
features=()
if ((mismatch)); then
  case "$(uname -m)" in
    x86_64) targets=(x86_64-unknown-linux-musl) ;;
    aarch64 | arm64) targets=(aarch64-unknown-linux-musl) ;;
    *) echo "Build server FAILED: no musl target for the machine '$(uname -m)'." >&2; exit 1 ;;
  esac
  out="target/brood-server-mismatch"
  features=(--features protocol-mismatch)
fi

for target in "${targets[@]}"; do
  echo "Build server: $target${features[*]:+ (${features[*]})}"
  cargo build --locked --release -p brood-server --target "$target" "${features[@]}" \
    || { echo "Build server FAILED: $target" >&2; exit 1; }
  mkdir -p "$out/$target"
  cp "target/$target/release/brood-server" "$out/$target/brood-server" || exit 1
done
echo "Build server: the binaries lie under $out/."
