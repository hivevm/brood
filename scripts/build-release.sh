#!/usr/bin/env bash
#
# Builds the release archive of Brood for Linux (OPS-release-is-one-static-archive §10–§12). It
# builds the Brood Server for both musl targets through scripts/build-server.sh first, then brood
# static for x86_64-unknown-linux-musl with both servers embedded through BROOD_EMBED_SERVER_DIR
# (OPS-release-is-one-static-archive §5, §10). It packs brood, the licences, and the README, and no
# folder brood-server/, in one folder brood-<version>/, as
#
#   target/dist/brood-<version>-x86_64-unknown-linux-musl.tar.gz
#   target/dist/SHA256SUMS
#
# With --check-tag it only checks the version of a tag and builds nothing
# (OPS-release-is-one-static-archive §8, §9): it must have the form X.Y.Z, equal the workspace's
# version in Cargo.toml, and name a tag version/<version> on the commit checked out, which lies on
# origin/main. The release workflow runs it first, then scripts/check-build.sh, then this script
# without the flag, which checks the form and Cargo.toml again.
#
# With --check-inputs, which takes no version, it checks what a release needs without building:
# the workspace's version has the form X.Y.Z, and the licences, the README, and
# scripts/build-server.sh are in place. nuc gate runs it, so that a push finds a
# release broken before a human starts one.
#
# The archive is packed in a fixed order, with the owners and times set. Two packings with the same
# SOURCE_DATE_EPOCH (0 where unset; the release workflow sets the commit's time) differ only where
# the binaries do; the binaries themselves are not claimed reproducible.
#
# Usage:
#     scripts/build-release.sh [--root <dir>] [--check-tag] <X.Y.Z>
#     scripts/build-release.sh [--root <dir>] --check-inputs
# Exit code 0 on success, 1 when the version is refused or a step fails, 2 on wrong arguments.
# shellcheck source-path=SCRIPTDIR source=../.agents/lib/bash.sh
# shellcheck source-path=SCRIPTDIR source=../.agents/lib/root.sh

set -uo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/../.agents/lib/bash.sh"
source "$(dirname "${BASH_SOURCE[0]}")/../.agents/lib/root.sh"
usage="scripts/build-release.sh [--root <dir>] [--check-tag] <X.Y.Z> | --check-inputs"
enter_root "${BASH_SOURCE[0]}" "$usage" "$@"
set -- "${ARGS[@]}"
refuse() { echo "Release FAILED: $1" >&2; exit 1; }
# workspace_version — the version of [workspace.package] in Cargo.toml.
workspace_version() {
  sed -n '/^\[workspace\.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p}' Cargo.toml 2>/dev/null
}

if [[ "${1-}" == --check-inputs ]]; then
  shift
  rest_args "${BASH_SOURCE[0]}" "$usage" 0 "$@"
  declared="$(workspace_version)"
  [[ "$declared" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] \
    || refuse "the workspace's version in Cargo.toml, '$declared', is no X.Y.Z [release/inputs:version]"
  for f in LICENSE-MIT LICENSE-APACHE README.md scripts/build-server.sh; do
    [[ -f "$f" ]] || refuse "$f is missing, which a release packs or runs [release/inputs:files]"
  done
  echo "Release: the inputs of version $declared are in place. [release/inputs:passed]"
  exit 0
fi

only_check=0
if [[ "${1-}" == --check-tag ]]; then
  only_check=1
  shift
fi
rest_args "${BASH_SOURCE[0]}" "$usage" 1 "$@"
version="${1-}"
declared="$(workspace_version)"

[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] \
  || refuse "'$version' is no version of the form X.Y.Z [release/version:form]"
[[ "$version" == "$declared" ]] \
  || refuse "the version $version is not the workspace's, $declared in Cargo.toml; move it in a pull request first [release/version:cargo]"
if ((only_check)); then
  tagged="$(git rev-parse -q --verify "refs/tags/version/$version^{commit}")" \
    || refuse "no tag version/$version names the release; push it first [release/tag:missing]"
  [[ "$tagged" == "$(git rev-parse HEAD)" ]] \
    || refuse "the tag version/$version names $tagged, not the commit checked out [release/tag:elsewhere]"
  git rev-parse -q --verify refs/remotes/origin/main >/dev/null \
    || refuse "origin/main is not fetched, so the tag's place cannot be told [release/tag:no-main]"
  git merge-base --is-ancestor HEAD refs/remotes/origin/main \
    || refuse "the tag version/$version names a commit that is not on main [release/tag:off-main]"
  echo "Release: tag version/$version checked."
  exit 0
fi

host=x86_64-unknown-linux-musl
servers=(x86_64-unknown-linux-musl aarch64-unknown-linux-musl)
out="target/dist"
name="brood-$version"
stage="$out/stage/$name"

bash scripts/build-server.sh || refuse "the Brood Server did not build [release/build:server]"
for target in "${servers[@]}"; do
  [[ -f "target/brood-server/$target/brood-server" ]] \
    || refuse "no Brood Server binary for $target [release/build:server]"
done
echo "Release: brood for $host, with the Brood Servers embedded"
BROOD_EMBED_SERVER_DIR="$ROOT/target/brood-server" \
  cargo build --locked --release -p brood-cli --target "$host" \
  || refuse "brood did not build for $host [release/build:cli]"

rm -rf "$out/stage"
mkdir -p "$stage" || exit 1
cp "target/$host/release/brood" "$stage/brood" || refuse "no brood binary for $host [release/build:cli]"
cp LICENSE-MIT LICENSE-APACHE README.md "$stage/" || refuse "a licence or the README is missing [release/pack:files]"
chmod 0755 "$stage/brood"

archive="$name-$host.tar.gz"
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@${SOURCE_DATE_EPOCH:-0}" \
  -C "$out/stage" -cf - "$name" | gzip -n > "$out/$archive" \
  || refuse "the archive could not be packed [release/pack:tar]"
(cd "$out" && sha256sum "$archive" > SHA256SUMS) || refuse "no checksum [release/pack:sum]"
rm -rf "$out/stage"
echo "Release: $out/$archive and $out/SHA256SUMS. [release/build:passed]"
