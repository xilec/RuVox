#!/usr/bin/env bash
# Normalization audit: normalize one text for a set of engine profiles and
# collect every artefact the audit report is built from. The audit itself
# (judging the readings) stays with the agent; this script only produces the
# evidence so no one has to retype the probe or the filter.
#
# Usage:
#   norm-audit.sh --text FILE [--out DIR] [--engines LIST] [--reading MODE]
#                 [--repo DIR] [--cargo CMD] [--keep-probe]
#
# Outputs, all under --out:
#   source.txt                     snapshot of the audited text
#   <engine>.<reading>.text.txt    normalized text (the probe's stdout)
#   <engine>.<reading>.spans.txt   profile header and spans (the probe's stderr)
#   model-input.txt                what Silero's frontend keeps of the narrated text
#   candidates.md                  fragments worth verifying
#   summary.txt                    the summary printed at the end
#
# The temporary `tts-normalize/src/bin/normdump.rs` is removed on exit unless
# --keep-probe is given. It is a plain `bin` target, so a run costs a fraction
# of a second once the workspace is warm.
set -euo pipefail

SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

usage() {
  cat <<'USAGE'
Usage: norm-audit.sh --text FILE [options]

  --text FILE      source text to audit, byte-exact (required; "-" reads stdin)
  --out DIR        output directory (default: <repo>/tmp/norm-audit)
  --engines LIST   comma-separated: teratts,silero_native,piper,gigaedge,silero
                   (default: teratts,silero_native,piper,gigaedge)
  --reading MODE   auto | native | narrated (default: auto)
  --repo DIR       RuVox checkout (default: the checkout this skill lives in)
  --cargo CMD      cargo command (default: $CARGO or "cargo"; outside the agent
                   sandbox use --cargo "nix develop -c cargo")
  --keep-probe     keep the temporary bin target (debugging only)
  -h, --help       this help

Exit status: 0 on success, 1 on a failed run, 2 on a usage error.
USAGE
}

die() {
  printf 'norm-audit: %s\n' "$*" >&2
  exit 2
}

TEXT=""
OUT=""
REPO=""
ENGINES="teratts,silero_native,piper,gigaedge"
READING="auto"
KEEP_PROBE=0
CARGO_CMD=${CARGO:-cargo}

while [ $# -gt 0 ]; do
  case "$1" in
    --text) TEXT=${2:-}; shift 2 ;;
    --out) OUT=${2:-}; shift 2 ;;
    --repo) REPO=${2:-}; shift 2 ;;
    --engines) ENGINES=${2:-}; shift 2 ;;
    --reading) READING=${2:-}; shift 2 ;;
    --cargo) CARGO_CMD=${2:-}; shift 2 ;;
    --keep-probe) KEEP_PROBE=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) die "unknown option: $1 (see --help)" ;;
  esac
done

[ -n "$TEXT" ] || die "--text is required (see --help)"

case "$READING" in
  auto|native|narrated) ;;
  *) die "unknown --reading: $READING (auto|native|narrated)" ;;
esac

if [ -z "$REPO" ]; then
  REPO=$(git -C "$SCRIPT_DIR" rev-parse --show-toplevel 2>/dev/null || pwd)
fi
REPO=$(cd "$REPO" && pwd)
[ -f "$REPO/tts-normalize/Cargo.toml" ] \
  || die "$REPO is not the RuVox checkout (tts-normalize/Cargo.toml is missing)"

command -v node >/dev/null 2>&1 || die "node is required for the model-input filter"
command -v sha256sum >/dev/null 2>&1 || die "sha256sum is required"

OUT=${OUT:-"$REPO/tmp/norm-audit"}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)

# Drop this run's own artefacts only: never anything else in --out.
rm -f "$OUT"/*.text.txt "$OUT"/*.spans.txt "$OUT"/source.txt \
      "$OUT"/model-input.txt "$OUT"/candidates.md "$OUT"/summary.txt

if [ "$TEXT" = "-" ]; then
  cat > "$OUT/source.txt"
else
  [ -f "$TEXT" ] || die "text file not found: $TEXT"
  cp -- "$TEXT" "$OUT/source.txt"
fi

PROBE_DIR="$REPO/tts-normalize/src/bin"
PROBE="$PROBE_DIR/normdump.rs"
[ ! -e "$PROBE" ] \
  || die "$PROBE already exists — remove it or audit another checkout"
mkdir -p "$PROBE_DIR"
cp -- "$SCRIPT_DIR/normdump.rs" "$PROBE"

cleanup() {
  if [ "$KEEP_PROBE" -eq 0 ]; then
    rm -f "$PROBE"
    rmdir "$PROBE_DIR" 2>/dev/null || true
  fi
}
# Idempotent: called explicitly before the summary and again by the trap.
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# shellcheck disable=SC2206  # the list is comma- or space-separated on purpose
ENGINE_LIST=(${ENGINES//,/ })
[ "${#ENGINE_LIST[@]}" -gt 0 ] || die "--engines is empty"

for engine in "${ENGINE_LIST[@]}"; do
  case "$engine" in
    teratts|silero_native|silero|piper|gigaedge) ;;
    *) die "unknown engine: $engine" ;;
  esac

  # shellcheck disable=SC2086  # CARGO may carry arguments ("nix develop -c cargo")
  if ! ( cd "$REPO" && $CARGO_CMD run -q -p tts-normalize --bin normdump -- \
           "$engine" "$READING" ) \
         < "$OUT/source.txt" \
         > "$OUT/$engine.$READING.text.txt" \
         2> "$OUT/$engine.$READING.spans.txt"; then
    printf 'norm-audit: %s/%s failed; last lines of its stderr:\n' \
      "$engine" "$READING" >&2
    tail -n 20 "$OUT/$engine.$READING.spans.txt" >&2 || true
    exit 1
  fi
  printf 'ran %s/%s\n' "$engine" "$READING"
done

# The narrated route is where Latin and separators have to be gone; TeraTTS
# reads Latin natively, so its text is not a narration baseline.
NARRATED_ENGINE=""
for engine in "${ENGINE_LIST[@]}"; do
  case "$engine" in
    silero_native|silero|piper|gigaedge) NARRATED_ENGINE=$engine; break ;;
  esac
done

if [ -n "$NARRATED_ENGINE" ]; then
  node "$SCRIPT_DIR/norm-scan.mjs" model-input \
    < "$OUT/$NARRATED_ENGINE.$READING.text.txt" > "$OUT/model-input.txt"
  node "$SCRIPT_DIR/norm-scan.mjs" candidates \
    --source "$OUT/source.txt" \
    --narrated "$OUT/$NARRATED_ENGINE.$READING.text.txt" \
    --out "$OUT/candidates.md"
else
  node "$SCRIPT_DIR/norm-scan.mjs" candidates \
    --source "$OUT/source.txt" \
    --out "$OUT/candidates.md"
fi

cleanup

{
  printf 'repo: %s\n' "$REPO"
  printf 'source: %s (%s bytes)\n' \
    "$OUT/source.txt" "$(wc -c < "$OUT/source.txt" | tr -d ' ')"
  printf 'reading: %s\n' "$READING"
  printf 'engines: %s\n' "${ENGINE_LIST[*]}"
  printf '\nnormalized text (identical hashes = identical text):\n'

  declare -A FIRST_ENGINE=()
  for engine in "${ENGINE_LIST[@]}"; do
    file="$OUT/$engine.$READING.text.txt"
    hash=$(sha256sum "$file" | cut -d' ' -f1)
    short=${hash:0:12}
    if [ -n "${FIRST_ENGINE[$hash]:-}" ]; then
      printf '  %-22s %s  = %s\n' "$engine/$READING" "$short" "${FIRST_ENGINE[$hash]}"
    else
      FIRST_ENGINE[$hash]="$engine"
      printf '  %-22s %s\n' "$engine/$READING" "$short"
    fi
  done

  printf '\n'
  if [ -n "$NARRATED_ENGINE" ]; then
    printf 'model input: %s (%s bytes, Silero v5_ru alphabet)\n' \
      "$OUT/model-input.txt" "$(wc -c < "$OUT/model-input.txt" | tr -d ' ')"
    printf '  mirrored for %s/%s; other engines filter their own alphabet, so\n' \
      "$NARRATED_ENGINE" "$READING"
    printf '  for them treat this file as a hint, not as their real input\n'
  else
    printf 'model input: skipped (no narrated engine in --engines)\n'
  fi
  printf 'candidates: %s/candidates.md\n' "$OUT"
  if [ "$KEEP_PROBE" -eq 1 ]; then
    printf 'probe: kept at %s (remove it before committing)\n' "$PROBE"
  else
    printf 'probe: removed\n'
  fi
} > "$OUT/summary.txt"

cat "$OUT/summary.txt"
