#!/usr/bin/env bash
#
# Check: how the workflows reference their actions (SEC-action-refs-sha-for-release §4). Every
# workflow but the release workflow by major version tag, kept current by Dependabot; the release
# workflow, which holds the rights to publish, by full commit SHA.
#
# It runs scripts/sensor-action-refs.sh twice, each time on a temporary root that holds only the
# workflows of one form: with --require major-tag on every workflow under .github/workflows/ but
# release.yml, together with .github/dependabot.yml, and with --require sha on release.yml. The
# sensor itself stays the template's.
#
# Usage:
#     scripts/check-action-refs.sh [--root <dir>]
# Exit code 0 when both forms hold, 1 when either fails, 2 on wrong arguments.
# shellcheck source-path=SCRIPTDIR source=lib/bash.sh
# shellcheck source-path=SCRIPTDIR source=lib/root.sh

set -uo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib/bash.sh"
source "$(dirname "${BASH_SOURCE[0]}")/lib/root.sh"
usage="scripts/check-action-refs.sh [--root <dir>]"
enter_root "${BASH_SOURCE[0]}" "$usage" "$@"
set -- "${ARGS[@]}"
rest_args "${BASH_SOURCE[0]}" "$usage" 0 "$@"

sensor="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/sensor-action-refs.sh"
release=".github/workflows/release.yml"
tmp="$(mktemp -d)" || exit 1
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/tag/.github/workflows" "$tmp/sha/.github/workflows" || exit 1
for f in .github/workflows/*.yml .github/workflows/*.yaml; do
  [[ -f "$f" ]] || continue
  if [[ "$f" == "$release" ]]; then
    cp "$f" "$tmp/sha/$f"
  else
    cp "$f" "$tmp/tag/$f"
  fi
done
[[ -f .github/dependabot.yml ]] && cp .github/dependabot.yml "$tmp/tag/.github/dependabot.yml"

status=0
echo "Action references: every workflow but $release, by major tag"
bash "$sensor" --root "$tmp/tag" --require major-tag || status=1
if [[ -f "$release" ]]; then
  echo "Action references: $release, by commit SHA"
  bash "$sensor" --root "$tmp/sha" --require sha || status=1
fi
if ((status)); then
  echo "Action references FAILED: a workflow references an action in the form its file does not take [action-refs/check:failed]" >&2
  exit 1
fi
echo "Action references: both forms hold. [action-refs/check:passed]"
