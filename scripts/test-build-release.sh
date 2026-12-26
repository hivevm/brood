#!/usr/bin/env bash
# The conditions run in an inner bash, which expands their arguments.
# shellcheck disable=SC2016
#
# Self-test of scripts/build-release.sh.
# Verifies: OPS-releases-with-one-binary OPS-server-embedded-in-brood
#
# Each case builds a fixture repository under a temporary directory: a Cargo.toml with a
# workspace version, the licences and the README, a fake scripts/build-server.sh that writes the
# two server binaries, and a PATH whose cargo writes the brood binary. The fake cargo builds brood
# only where BROOD_EMBED_SERVER_DIR names the absolute folder that holds both servers already
# (OPS-server-embedded-in-brood §8). It checks the refusals of --check-tag (a version not of the
# form X.Y.Z, one that is not the workspace's, no tag, a tag on another commit, no origin/main, a
# commit off main), --check-inputs, and, for a build, the archive's layout without a folder
# brood-server/, its modes, and that SHA256SUMS checks it.
#
# Inputs: scripts/build-release.sh scripts/lib/ .agents/lib/
#
# Usage:
#     scripts/test-build-release.sh
# Exit code 0 when every case passes, 1 otherwise.

set -uo pipefail

# shellcheck source-path=SCRIPTDIR source=lib/selftest.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/selftest.sh"
# The fixtures commit and tag as an identity of their own: a runner has no git identity, and the
# library drops one the environment set.
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
SCRIPT="$ROOT/scripts/build-release.sh"

# repo <dir> — a fixture repository whose workspace version is 1.2.3.
repo() {
  mkdir -p "$1/scripts" || exit 1
  printf '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "1.2.3"\nedition = "2024"\n' \
    > "$1/Cargo.toml"
  for f in LICENSE-MIT LICENSE-APACHE README.md; do echo "$f" > "$1/$f"; done
  cat > "$1/scripts/build-server.sh" <<'EOF'
#!/usr/bin/env bash
for t in x86_64-unknown-linux-musl aarch64-unknown-linux-musl; do
  mkdir -p "target/brood-server/$t" && echo "server $t" > "target/brood-server/$t/brood-server"
done
EOF
  git -C "$1" init -q && git -C "$1" add -A && git -C "$1" commit -qm init
}

bin="$work/bin"
mkdir -p "$bin"
cat > "$bin/cargo" <<'EOF'
#!/usr/bin/env bash
# The brood binary of a release build, where the arguments say which build it is, and the
# variable names the servers built before it.
[[ "$*" == "build --locked --release -p brood-cli --target x86_64-unknown-linux-musl" ]] || exit 9
[[ "$BROOD_EMBED_SERVER_DIR" == "$PWD/target/brood-server" ]] || exit 8
for t in x86_64-unknown-linux-musl aarch64-unknown-linux-musl; do
  [[ -f "$BROOD_EMBED_SERVER_DIR/$t/brood-server" ]] || exit 7
done
mkdir -p target/x86_64-unknown-linux-musl/release && echo brood > target/x86_64-unknown-linux-musl/release/brood
EOF
chmod +x "$bin/cargo"
export PATH="$bin:$PATH"

# refused <name> <key> <args...> — the script fails with the key in its output.
refused() {
  local name="$1" key="$2"; shift 2
  local out
  out="$(bash "$SCRIPT" "$@" 2>&1)"
  check "$name" bash -c '[[ $1 -ne 0 && "$2" == *"$3"* ]]' _ "$?" "$out" "$key"
}

d="$work/repo"
repo "$d"
refused "a version not of the form X.Y.Z is refused" "release/version:form" --root "$d" --check-tag 1.2
refused "a version not the workspace's is refused" "release/version:cargo" --root "$d" --check-tag 1.2.4
refused "a build checks the version too" "release/version:cargo" --root "$d" 1.2.4
refused "a version without its tag is refused" "release/tag:missing" --root "$d" --check-tag 1.2.3
git -C "$d" tag -a version/1.2.3 -m "notes"
refused "a tag without origin/main fetched is refused" "release/tag:no-main" --root "$d" --check-tag 1.2.3
git -C "$d" update-ref refs/remotes/origin/main HEAD
check "an annotated tag on the commit checked out, on main, passes" \
  bash -c 'bash "$1" --root "$2" --check-tag 1.2.3 >/dev/null' _ "$SCRIPT" "$d"
git -C "$d" commit -q --allow-empty -m later
refused "a tag on another commit is refused" "release/tag:elsewhere" --root "$d" --check-tag 1.2.3
git -C "$d" tag -f -a version/1.2.3 -m "notes" >/dev/null
refused "a tag on a commit off main is refused" "release/tag:off-main" --root "$d" --check-tag 1.2.3
git -C "$d" update-ref refs/remotes/origin/main HEAD

out="$(bash "$SCRIPT" --root "$d" 1.2.3 2>&1)"
check "a build passes" bash -c '[[ "$1" == *"release/build:passed"* ]]' _ "$out"
archive="$d/target/dist/brood-1.2.3-x86_64-unknown-linux-musl.tar.gz"
check "the archive is written" test -f "$archive"
listing="$(tar -tvzf "$archive" 2>/dev/null)"
names="$(tar -tzf "$archive" 2>/dev/null | tr '\n' ' ')"
check "the archive holds brood, the licences, and the README alone, and no folder brood-server/" \
  bash -c '[[ "$1" == "$2" ]]' _ "$names" \
  "brood-1.2.3/ brood-1.2.3/LICENSE-APACHE brood-1.2.3/LICENSE-MIT brood-1.2.3/README.md brood-1.2.3/brood "
check "brood-1.2.3/brood is executable and owned by root" \
  bash -c 'grep -qE "^-rwxr-xr-x 0/0 .* brood-1.2.3/brood\$" <<< "$1"' _ "$listing"
first="$(cat "$d/target/dist/SHA256SUMS")"
SOURCE_DATE_EPOCH=0 bash "$SCRIPT" --root "$d" 1.2.3 >/dev/null 2>&1
check "two packings of one build are the same archive" \
  bash -c '[[ "$1" == "$(cat "$2")" ]]' _ "$first" "$d/target/dist/SHA256SUMS"
check "SHA256SUMS checks the archive" bash -c 'cd "$1" && sha256sum -c --quiet SHA256SUMS' _ "$d/target/dist"
check "the stage is gone" test ! -e "$d/target/dist/stage"

check "--check-inputs passes where the inputs are in place" \
  bash -c 'grep -q release/inputs:passed <<< "$(bash "$1" --root "$2" --check-inputs)"' _ "$SCRIPT" "$d"
rm "$d/LICENSE-MIT"
refused "--check-inputs refuses a missing licence" "release/inputs:files" --root "$d" --check-inputs
check "the script refuses a missing version" \
  bash -c '! bash "$1" --root "$2" >/dev/null 2>&1' _ "$SCRIPT" "$d"

summary "Build release self-test"
