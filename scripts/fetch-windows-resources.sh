#!/usr/bin/env bash
# Downloads and verifies the third-party Windows binaries that get bundled
# into the NSIS installer (OpenSpec change windows-installer-and-release,
# decision D2). Runs on the Windows CI runner under Git Bash; also usable
# locally on NixOS for a manual installer build.
#
# Versions and sha256 are pinned here — bump both together.
#
#   mpv          shinchiro/mpv-winbuild-cmake release (7z) — the player
#                subprocess; lands at <install>/mpv/mpv.exe
#   vulkan-1.dll copied from the runner's System32 — mpv.exe hard-imports
#                it, and a clean Windows without GPU drivers lacks it
#   onnxruntime  PyPI wheel — dlopened by ort (load-dynamic); lands next to the exe
#   VC++ CRT     copied app-local from the runner's Visual Studio,
#                located via vswhere (license allows shipping these DLLs
#                next to the exe). A clean Windows has no MSVCP140.dll —
#                the first v0.3.0 VM run failed to start without it.
#
# espeak-ng-data is NOT here: it is extracted from the espeak-rs-sys build
# tree after `cargo build` (see release.yml), so it always matches the
# linked library version.

set -euo pipefail

MPV_TAG="20260814"
MPV_ARCHIVE="mpv-x86_64-${MPV_TAG}-git-7b8915bc1d.7z"
MPV_URL="https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/${MPV_TAG}/${MPV_ARCHIVE}"
MPV_SHA256="1bf3b029da2c98e605e00e85f21ee3142f22a1dcc4ceb5c827b5c51e36e390f9"

# The shinchiro 7z carries no license text; the spec (windows-installer)
# requires one — fetch mpv's Copyright file from the matching upstream tag.
MPV_COPYRIGHT_URL="https://raw.githubusercontent.com/mpv-player/mpv/v0.41.0/Copyright"
MPV_COPYRIGHT_SHA256="bfe9ee4cceabcb8ecbfadf208d04156f73d801e6a57369a5606bb8341e204a23"

ORT_VERSION="1.24.2"
ORT_WHEEL="onnxruntime-${ORT_VERSION}-cp312-cp312-win_amd64.whl"
ORT_URL="https://files.pythonhosted.org/packages/ee/62/9d725326f933bf8323e309956a17e52d33fb59d35bb5dda1886f94352938/${ORT_WHEEL}"
ORT_SHA256="ebcee9276420a65e5fa08b05f18379c2271b5992617e5bdc0d0d6c5ea395c1a1"
# Destination layout consumed by bundle.resources in tauri.conf.json.
RESOURCES_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/src-tauri/resources"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch() {
  local url=$1 out=$2 sha=$3 attempt=1
  while [ "$attempt" -le 3 ]; do
    echo ">> $out (attempt $attempt)"
    if curl -fL --retry 2 --retry-delay 5 -o "$out" "$url" \
       && echo "$sha  $out" | sha256sum -c - >/dev/null; then
      return 0
    fi
    attempt=$((attempt + 1))
    [ "$attempt" -le 3 ] || { echo "error: download failed: $url" >&2; return 1; }
  done
}

case "${1:-}" in
  --check-ort)
    fetch "$ORT_URL" "$TMP_DIR/$ORT_WHEEL" "$ORT_SHA256"
    7z l "$TMP_DIR/$ORT_WHEEL" | grep -F 'onnxruntime/capi/onnxruntime.dll' >/dev/null
    echo ">> ORT wheel ok"
    exit 0
    ;;
  "")
    ;;
  *)
    echo "error: unknown argument: $1" >&2
    exit 1
    ;;
esac

fetch "$MPV_URL" "$TMP_DIR/$MPV_ARCHIVE" "$MPV_SHA256"
fetch "$ORT_URL" "$TMP_DIR/$ORT_WHEEL" "$ORT_SHA256"
fetch "$MPV_COPYRIGHT_URL" "$TMP_DIR/mpv-Copyright" "$MPV_COPYRIGHT_SHA256"

mkdir -p "$RESOURCES_DIR/mpv"
7z x -y -o"$RESOURCES_DIR/mpv" "$TMP_DIR/$MPV_ARCHIVE" >/dev/null
cp "$TMP_DIR/mpv-Copyright" "$RESOURCES_DIR/mpv/Copyright"

# The shinchiro mpv.exe has vulkan-1.dll as a HARD import (delay import
# table is empty — verified with objdump), so it cannot start at all on a
# clean Windows without GPU drivers (second v0.3.0 VM failure). Copy the
# Khronos loader (Apache-2.0, redistributable) from the runner's System32
# next to mpv.exe; with no ICD present, mpv just never picks the Vulkan
# path. Off-runner the DLL does not exist — warn and skip.
if [ -f /c/Windows/System32/vulkan-1.dll ]; then
  cp /c/Windows/System32/vulkan-1.dll "$RESOURCES_DIR/mpv/"
  echo ">> vulkan-1.dll bundled next to mpv.exe"
else
  echo ">> WARN: vulkan-1.dll not found (expected off-runner); skipping"
fi

# Only the native DLL inside the wheel is bundled; the Python extension and
# providers DLL stay out of the installer.
7z x -y -o"$TMP_DIR/ort" "$TMP_DIR/$ORT_WHEEL" \
  "onnxruntime/capi/onnxruntime.dll" >/dev/null
cp "$TMP_DIR/ort/onnxruntime/capi/onnxruntime.dll" \
  "$RESOURCES_DIR/onnxruntime.dll"
# VC++ 2015+ CRT, app-local. Not a download: copied from the runner's
# Visual Studio install. Located via vswhere — the VS root moves between
# runner images (2022 → 18) and hardcoding it already burned one release
# run. Off-runner (local NixOS) vswhere does not exist — warn and skip.
VSWHERE="/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
CRT_SRC=""
if [ -x "$VSWHERE" ]; then
  VS_UNIX=$(cygpath -u "$("$VSWHERE" -latest -property installationPath | tr -d '\r')" 2>/dev/null || true)
  if [ -n "${VS_UNIX:-}" ]; then
    CRT_SRC=$(ls -d "$VS_UNIX"/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT 2>/dev/null | sort -V | tail -1 || true)
  fi
fi
if [ -n "$CRT_SRC" ]; then
  mkdir -p "$RESOURCES_DIR/crt"
  cp "$CRT_SRC"/*.dll "$RESOURCES_DIR/crt/"
  # The committed placeholder only exists to satisfy tauri-build's
  # compile-time glob check; it must NOT reach the installer.
  rm -f "$RESOURCES_DIR/crt/PLACEHOLDER.dll"
  echo ">> CRT bundled app-local from $CRT_SRC"
else
  echo ">> WARN: VS CRT redist not found (expected off-runner); skipping app-local CRT"
fi

echo "OK: resources ready in $RESOURCES_DIR"
