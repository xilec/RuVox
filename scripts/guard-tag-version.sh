#!/usr/bin/env bash
# Guard: a tag pushed without bumping every copy of the app version would
# make the freshly installed app OLDER than latest.json — an update prompt
# loop on every start, and a Nix package advertising a stale version. Fail
# fast, before the expensive build. Used by both release jobs
# (.github/workflows/release.yml).
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

tag="${1:?usage: guard-tag-version.sh <tag>}"
version="${tag#v}"
failed=0

jq_version() {
  jq -er .version "$1"
}

cargo_version() {
  awk -F'"' '/^version = / { print $2; exit }' "$1"
}

lock_version() {
  awk '/^name = "ruvox-tauri"$/ { found = 1; next }
       found && /^version = / { gsub(/"/, "", $3); print $3; exit }' "$1"
}

check() {
  local label="$1" file="$2" parser="$3" actual
  if [ ! -f "$file" ]; then
    echo "::error::cannot read version from $file: file missing"
    failed=1
    return
  fi
  if ! actual="$("$parser" "$file")"; then
    echo "::error::cannot read version from $file"
    failed=1
    return
  fi
  if [ -z "$actual" ]; then
    echo "::error::cannot read version from $file"
    failed=1
    return
  fi
  if [ "$actual" != "$version" ]; then
    echo "::error::tag $tag does not match $label version $actual — bump every copy first"
    failed=1
  fi
}

check "src-tauri/tauri.conf.json" src-tauri/tauri.conf.json jq_version
check "package.json" package.json jq_version
check "src-tauri/Cargo.toml" src-tauri/Cargo.toml cargo_version
check "Cargo.lock (ruvox-tauri)" Cargo.lock lock_version

exit "$failed"
