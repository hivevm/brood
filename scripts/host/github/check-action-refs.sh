#!/usr/bin/env bash
#
# Check: how the workflows reference their actions (SEC-release-actions-pinned-by-sha §4). Every
# workflow but the release workflow by major version tag, kept current by Dependabot; the release
# workflow, which holds the rights to publish, by full commit SHA.
#
# It runs sensor-action-refs.sh beside it twice, each time on a temporary root that holds only the
# workflows of one form: with --require major-tag on every workflow under .github/workflows/ but
# release.yml, together with .github/dependabot.yml, and with --require sha on release.yml (or
# release.yaml). Each SHA there must be followed by the release it is, as '# vX.Y.Z'. The sensor
# itself stays the template's.
#
# Verifies: SEC-release-actions-pinned-by-sha — fails on an action outside release.yml not
# referenced by its major tag, and on one in release.yml not pinned by commit SHA.
#
# Usage:
#     scripts/host/github/check-action-refs.sh [--root <dir>]
# Exit code 0 when both forms hold, 1 when either fails, 2 on wrong arguments.
# shellcheck source-path=SCRIPTDIR source=../../lib/bash.sh
# shellcheck source-path=SCRIPTDIR source=../../lib/root.sh

set -uo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/../../lib/bash.sh"
source "$(dirname "${BASH_SOURCE[0]}")/../../lib/root.sh"
usage="scripts/host/github/check-action-refs.sh [--root <dir>]"
enter_root "${BASH_SOURCE[0]}" "$usage" "$@"
set -- "${ARGS[@]}"
rest_args "${BASH_SOURCE[0]}" "$usage" 0 "$@"

sensor="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/sensor-action-refs.sh"
release=""
tmp="$(mktemp -d)" || exit 1
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/tag/.github/workflows" "$tmp/sha/.github/workflows" || exit 1
for f in .github/workflows/*.yml .github/workflows/*.yaml; do
  [[ -f "$f" ]] || continue
  if [[ "${f##*/}" == release.yml || "${f##*/}" == release.yaml ]]; then
    release="$f"
    cp "$f" "$tmp/sha/$f"
  else
    cp "$f" "$tmp/tag/$f"
  fi
done
[[ -f .github/dependabot.yml ]] && cp .github/dependabot.yml "$tmp/tag/.github/dependabot.yml"

status=0
echo "Action references: every workflow but the release workflow, by major tag"
bash "$sensor" --root "$tmp/tag" --require major-tag || status=1
if [[ -n "$release" ]]; then
  echo "Action references: $release, by commit SHA"
  bash "$sensor" --root "$tmp/sha" --require sha || status=1
  # Each SHA names the release it is, for a reader and for Dependabot's label (§2).
  while IFS= read -r line; do
    echo "Action references: $release: '${line#"${line%%[![:space:]]*}"}' names no release after the SHA, as '# vX.Y.Z'" >&2
    status=1
  done < <(grep -E '^[[:space:]]*-?[[:space:]]*uses:[[:space:]]+[^#[:space:]]+@[0-9a-f]{40}' "$release" \
    | grep -vE '@[0-9a-f]{40}[[:space:]]+#[[:space:]]*v[0-9]+(\.[0-9]+)*[[:space:]]*$')
fi
if ((status)); then
  echo "Action references FAILED: a workflow references an action in the form its file does not take [action-refs/check:failed]" >&2
  exit 1
fi
echo "Action references: both forms hold. [action-refs/check:passed]"
