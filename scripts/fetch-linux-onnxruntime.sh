#!/usr/bin/env bash
# Downloads and verifies the Linux onnxruntime shared library used by the
# silero-native engine and by piper-rs. The Linux twin of the onnxruntime part
# of scripts/fetch-windows-resources.sh.
#
# The microsoft/onnxruntime GitHub repository and its release assets went away
# in November 2026 (https://github.com/microsoft/onnxruntime now returns 404).
# The identical native library ships inside the PyPI wheel, so fetch that and
# extract the versioned .so. Pin the wheel URL and sha256 together.
#
# `ort` is built with `load-dynamic` (see silero-native/Cargo.toml): it
# dlopens libonnxruntime at runtime from ORT_DYLIB_PATH, which the app sets
# to the bundled copy (src-tauri/src/lib.rs init_platform_env). The pinned
# version must match the ort-sys bindings (2.0.0-rc.12 targets the ONNX
# Runtime 1.24 API) — bump both together.
#
# Usage:
#   fetch-linux-onnxruntime.sh [--version VERSION] [--output PATH]
#   fetch-linux-onnxruntime.sh --check
#
# Defaults: version 1.24.1, output src-tauri/resources/libonnxruntime.so.
# The committed 0-byte placeholder keeps compile-time resource validation
# green between releases — never bundle a build where it is still a placeholder.

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
version="1.24.1"
target="$repo_root/src-tauri/resources/libonnxruntime.so"
do_check=false

while [ $# -gt 0 ]; do
    case "$1" in
        --version) [ $# -ge 2 ] || { echo "error: --version needs a value" >&2; exit 2; }; version="$2"; shift 2 ;;
        --output) [ $# -ge 2 ] || { echo "error: --output needs a value" >&2; exit 2; }; target="$2"; shift 2 ;;
        --check) do_check=true; shift ;;
        *) echo "error: unknown argument: $1" >&2; exit 1 ;;
    esac
done

check_target() {
    [ -s "$target" ] || { echo "error: $target is missing or a placeholder — run $0 first" >&2; exit 1; }
    head -c 4 "$target" | grep -q $'\x7fELF' || { echo "error: $target is not an ELF shared library" >&2; exit 1; }
}

if [ "$do_check" = true ]; then
    check_target
    exit 0
fi

case "$version" in
    1.24.1)
        url="https://files.pythonhosted.org/packages/7d/a1/43ad01b806a1821d1d6f98725edffcdbad54856775643718e9124a09bfbe/onnxruntime-1.24.1-cp312-cp312-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl"
        sha256="34b6119526eda12613f0d0498e2ae59563c247c370c9cef74c2fc93133dde157"
        ;;
    *)
        echo "error: unsupported ORT version $version; add its wheel URL and sha256 above" >&2
        exit 1
        ;;
esac

tmp_dir=$(mktemp -d)
trap 'rm -rf "$tmp_dir"; rm -f "$target.tmp"' EXIT

echo "==> downloading ORT $version wheel"
attempt=1
while [ "$attempt" -le 3 ]; do
    if wget -q --tries=2 --timeout=30 "$url" -O "$tmp_dir/ort.whl" \
       && echo "$sha256  $tmp_dir/ort.whl" | sha256sum -c - >/dev/null; then
        break
    fi
    if [ "$attempt" -lt 3 ]; then
        echo ">> attempt $attempt failed; retrying" >&2
        attempt=$((attempt + 1))
    else
        echo "error: failed to fetch ORT $version wheel" >&2
        exit 1
    fi
done

echo "==> extracting libonnxruntime.so.$version"
mkdir -p "$(dirname "$target")"
python3 - "$tmp_dir/ort.whl" "onnxruntime/capi/libonnxruntime.so.$version" "$target.tmp" <<'PY'
import shutil
import sys
import zipfile

wheel, member, target = sys.argv[1:]
with zipfile.ZipFile(wheel) as archive, archive.open(member) as src, open(target, "wb") as dst:
    shutil.copyfileobj(src, dst)
PY
mv "$target.tmp" "$target"

check_target
echo "==> ok: $target ($(stat -c%s "$target") bytes)"
