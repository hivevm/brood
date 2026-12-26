#!/usr/bin/env bash
#
# Check: how the workflows reference their actions (SEC-actions-pinned-checked-by-adapter §4).
# Every workflow but the release workflow by major version tag, kept current by Dependabot; the
# release workflow, which holds the rights to publish, by full commit SHA.
#
# It runs the template's sensor, 'nuc sense action-refs', twice, each time on a temporary git
# repository that holds only the workflows of one form and the minimum of this repository's
# nuc.toml: with --require major-tag on every workflow under .github/workflows/ but release.yml,
# together with .github/dependabot.yml, and with --require sha on release.yml (or release.yaml).
# Each SHA there must be followed by the release it is, as '# vX.Y.Z'. The sensor itself stays the
# template's.
#
# Verifies: SEC-actions-pinned-checked-by-adapter — fails on an action outside release.yml not
# referenced by its major tag, and on one in release.yml not pinned by commit SHA.
#
# Usage:
#     .github/scripts/check-action-refs.sh [--root <dir>]
# Exit code 0 when both forms hold, 1 when either fails, 2 on wrong arguments or where 'nuc'
# cannot read a temporary repository.
# shellcheck source-path=SCRIPTDIR source=../../.agents/lib/bash.sh
# shellcheck source-path=SCRIPTDIR source=../../.agents/lib/root.sh

set -uo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/../../.agents/lib/bash.sh"
source "$(dirname "${BASH_SOURCE[0]}")/../../.agents/lib/root.sh"
own="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
usage=".github/scripts/check-action-refs.sh [--root <dir>]"
enter_root "${BASH_SOURCE[0]}" "$usage" "$@"
set -- "${ARGS[@]}"
rest_args "${BASH_SOURCE[0]}" "$usage" 0 "$@"

# The sensor reads a git working tree with a nuc.toml at its root; this repository's minimum
# keeps the nuc that reads the temporary roots the one that reads this one.
minimum="$(grep -m 1 -E '^[[:space:]]*minimum[[:space:]]*=' "$own/nuc.toml")"
[[ -n "$minimum" ]] || { echo "check-action-refs.sh: $own/nuc.toml names no minimum" >&2; exit 2; }
release=""
tmp="$(mktemp -d)" || exit 1
trap 'rm -rf "$tmp"' EXIT
for form in tag sha; do
  mkdir -p "$tmp/$form/.github/workflows" || exit 1
  git init -q "$tmp/$form" || exit 2
  printf '%s\nrules = []\n' "$minimum" > "$tmp/$form/nuc.toml" || exit 1
done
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
# sense <root> <form> — run the sensor on a temporary root with --require <form>. A failure sets
# status; an exit code other than 0 or 1 means nuc did not read the root, and ends the check with 2.
sense() {
  local rc
  nuc sense action-refs --repo "$tmp/$1" --require "$2"
  rc=$?
  ((rc <= 1)) || { echo "check-action-refs.sh: nuc sense action-refs did not read $tmp/$1 (exit $rc)" >&2; exit 2; }
  ((rc == 0)) || status=1
}
echo "Action references: every workflow but the release workflow, by major tag"
sense tag major-tag
if [[ -n "$release" ]]; then
  echo "Action references: $release, by commit SHA"
  sense sha sha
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
