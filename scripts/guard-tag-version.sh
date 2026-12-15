#!/usr/bin/env bash
# Guard: a tag pushed without bumping every copy of the app version would
# make the freshly installed app OLDER than latest.json — an update prompt
# loop on every start, and a Nix package advertising a stale version. Fail
# fast, before the expensive build. Used by both release jobs
# (.github/workflows/release.yml).
set -euo pipefail

tag="${1:?usage: guard-tag-version.sh <tag>}"
version="${tag#v}"

jq_version() {
  jq -r .version "$1"
}

cargo_version() {
  awk -F'"' '/^version = / { print $2; exit }' "$1"
}

lock_version() {
  awk '/^name = "ruvox-tauri"$/ { found = 1; next }
       found && /^version = / { gsub(/"/, "", $3); print $3; exit }' Cargo.lock
}

check() {
  local label="$1" actual="$2"
  if [ "$actual" != "$version" ]; then
    echo "::error::tag $tag does not match $label version $actual — bump every copy first"
    failed=1
  fi
}

failed=0
check "src-tauri/tauri.conf.json" "$(jq_version src-tauri/tauri.conf.json)"
check "package.json" "$(jq_version package.json)"
check "src-tauri/Cargo.toml" "$(cargo_version src-tauri/Cargo.toml)"
check "Cargo.lock (ruvox-tauri)" "$(lock_version)"

exit "$failed"
