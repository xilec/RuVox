#!/usr/bin/env bash
# Run a RuVox development variant with its own profile, Vite port and app
# identity. Several variants then run side by side: each gets a separate
# RUVOX_DATA_DIR (history, audio, config, logs, preview), its own XDG roots
# (WebKit cache, etc.), a dedicated Vite/dev port, a distinct Tauri identifier
# and a version suffix shown in Settings.
#
# Usage:
#   scripts/dev-variant.sh <name> [--port N | N]
#
# Run from inside the Nix dev shell (or via `just dev-variant <name>`).
# Profiles live under tmp/dev-variants/<name>/ and can be deleted to reset.
# The cargo target dir stays the current worktree's shared one; set
# CARGO_TARGET_DIR yourself to isolate a variant's build tree.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$REPO_ROOT"

usage() {
  sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'
}

die() {
  echo "dev-variant: $*" >&2
  exit 1
}

NAME=""
PORT=""
while [ $# -gt 0 ]; do
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    --port)
      [ $# -ge 2 ] || die "--port requires a number"
      PORT="$2"
      shift 2
      ;;
    --port=*)
      PORT="${1#*=}"
      shift
      ;;
    -*)
      die "unknown option: $1"
      ;;
    *)
      if [ -z "$NAME" ]; then
        NAME="$1"
      elif [ -z "$PORT" ] && [[ "$1" =~ ^[0-9]+$ ]]; then
        PORT="$1"
      else
        die "unexpected argument: $1"
      fi
      shift
      ;;
  esac
done

[ -n "$NAME" ] || { usage >&2; exit 2; }
# Lowercase letter first: the name becomes a semver prerelease identifier
# (`<version>-dev.<name>`) and a GTK/Tauri identifier segment, so a purely
# numeric name with a leading zero would be rejected.
[[ "$NAME" =~ ^[a-z][a-z0-9-]{0,30}$ ]] \
  || die "variant name must match [a-z][a-z0-9-]{0,30} (got '$NAME')"

[ -x "$REPO_ROOT/node_modules/.bin/vite" ] \
  || die "frontend dependencies are missing; run 'pnpm install' in $REPO_ROOT first"
command -v pnpm >/dev/null 2>&1 || die "pnpm not found; enter the dev shell (nix develop) first"

HOST_XDG_CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
HOST_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"

VARIANTS_ROOT="$REPO_ROOT/tmp/dev-variants"
PROFILE="$VARIANTS_ROOT/$NAME"
DATA_DIR="$PROFILE/data"
PORT_FILE="$PROFILE/port"
INSTANCE_LOCK="$PROFILE/instance.lock"
VARIANT_CONFIG="$PROFILE/tauri.variant.json"
# Port claims and the allocation lock are per-user, not per-worktree: two
# agents running variants from different worktrees must still never pick the
# same port. The runtime dir is cleared on logout, which is fine because a
# live process holds the lock; stale files are unlocked and reused.
REGISTRY_DIR="${RUVOX_DEV_REGISTRY_DIR:-${XDG_RUNTIME_DIR:-/tmp}/ruvox-dev-variants-$(id -u)}"
mkdir -p "$PROFILE" "$REGISTRY_DIR"

# One live instance per variant: the lock is inherited by the dev process tree
# and released when it exits, so a second launch of the same variant fails
# instead of corrupting one profile from two processes.
exec 8>"$INSTANCE_LOCK"
if ! flock -n 8; then
  die "variant '$NAME' is already running (lock: $INSTANCE_LOCK)"
fi

port_in_use() {
  local port="$1"
  (exec 3<>"/dev/tcp/127.0.0.1/$port") >/dev/null 2>&1
}

valid_port() {
  local port="$1"
  [[ "$port" =~ ^[0-9]+$ ]] && [ "$port" -ge 1024 ] && [ "$port" -le 65535 ]
}

# Try to claim a port for this variant's lifetime. The lock file lives in the
# shared registry so a concurrent variant in another worktree sees it.
claim_port() {
  local port="$1"
  exec 7>"$REGISTRY_DIR/port-$port.lock"
  if flock -n 7; then
    return 0
  fi
  exec 7>&-
  return 1
}

# Allocate under a global lock so two variants started at once cannot pick the
# same port before either Vite has bound it.
exec 9>"$REGISTRY_DIR/.ports.lock"
flock 9
if [ -n "$PORT" ]; then
  [[ "$PORT" =~ ^[0-9]+$ ]] || die "--port must be numeric"
  valid_port "$PORT" || die "--port must be 1024..65535"
  port_in_use "$PORT" && die "port $PORT is already in use"
  claim_port "$PORT" || die "port $PORT is already assigned to another live variant"
else
  PORT=""
  if [ -f "$PORT_FILE" ]; then
    candidate="$(cat "$PORT_FILE" 2>/dev/null || true)"
    if [[ "$candidate" =~ ^[0-9]+$ ]] && valid_port "$candidate" \
      && ! port_in_use "$candidate" && claim_port "$candidate"; then
      PORT="$candidate"
    fi
  fi
  if [ -z "$PORT" ]; then
    base="${RUVOX_DEV_PORT_BASE:-1440}"
    for ((candidate=base; candidate<base+200; candidate++)); do
      if ! port_in_use "$candidate" && claim_port "$candidate"; then
        PORT="$candidate"
        break
      fi
    done
    [ -n "$PORT" ] || die "no free port in $base..$((base+199)); set RUVOX_DEV_PORT_BASE or --port"
  fi
fi
echo "$PORT" > "$PORT_FILE"
exec 9>&-

mkdir -p "$DATA_DIR" "$PROFILE/xdg-data" "$PROFILE/xdg-config" "$PROFILE/xdg-state" "$PROFILE/xdg-cache"

# Seed a new profile with the user's real config and dictionary so a variant
# starts with the usual engine/theme/language instead of the first-run prompt.
# Set RUVOX_DEV_SEED=0 to start from defaults; delete the profile dir to reset.
if [ "${RUVOX_DEV_SEED:-1}" != "0" ] && [ ! -f "$DATA_DIR/config.json" ]; then
  src_cfg="$HOST_XDG_CONFIG_HOME/ruvox/config.json"
  src_dict="$HOST_XDG_CONFIG_HOME/ruvox/user_dictionary.toml"
  [ -f "$src_cfg" ] && cp "$src_cfg" "$DATA_DIR/config.json"
  [ -f "$src_dict" ] && cp "$src_dict" "$DATA_DIR/user_dictionary.toml"
fi

# Share the heavy model bundles with the main profile instead of downloading
# them per variant. Everything else under the data root stays private.
if [ -L "$DATA_DIR/voices" ] && [ ! -d "$DATA_DIR/voices" ]; then
  rm -f "$DATA_DIR/voices"
fi
if [ ! -e "$DATA_DIR/voices" ]; then
  voices_src="${RUVOX_DEV_VOICES_ROOT:-$HOST_DATA_HOME/ruvox/voices}"
  if [ -d "$voices_src" ]; then
    ln -s "$voices_src" "$DATA_DIR/voices"
  else
    mkdir -p "$DATA_DIR/voices"
  fi
fi

BASE_VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version" 2>/dev/null \
  || sed -n 's/^  "version": "\([^"]*\)".*/\1/p' src-tauri/tauri.conf.json | head -1)"
[ -n "$BASE_VERSION" ] || BASE_VERSION="0.0.0"

cat > "$VARIANT_CONFIG" <<EOF
{
  "build": {
    "beforeDevCommand": "pnpm exec vite --port $PORT --strictPort",
    "devUrl": "http://127.0.0.1:$PORT"
  },
  "identifier": "com.ruvox.app.dev.$NAME",
  "version": "$BASE_VERSION-dev.$NAME"
}
EOF

# Branch or worktree name so the window title tells parallel sessions apart.
if [ -z "${RUVOX_VARIANT_CONTEXT:-}" ]; then
  branch="$(git -C "$REPO_ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null || true)"
  if [ -z "$branch" ] || [ "$branch" = "HEAD" ]; then
    branch="$(basename "$REPO_ROOT")"
  fi
  export RUVOX_VARIANT_CONTEXT="$branch"
fi

export RUVOX_VARIANT="$NAME"
export RUVOX_DISABLE_UPDATER=1
export RUVOX_DATA_DIR="$DATA_DIR"
export XDG_DATA_HOME="$PROFILE/xdg-data"
export XDG_CONFIG_HOME="$PROFILE/xdg-config"
export XDG_STATE_HOME="$PROFILE/xdg-state"
export XDG_CACHE_HOME="$PROFILE/xdg-cache"

# Background jobs (agents, CI shells) often lack the session display variables
# and GTK aborts with "Failed to initialize GTK" without them. Pick the
# Wayland socket of the running compositor when the caller passed neither.
if [ -z "${WAYLAND_DISPLAY:-}" ] && [ -z "${DISPLAY:-}" ] && [ -n "${XDG_RUNTIME_DIR:-}" ]; then
  for sock in "$XDG_RUNTIME_DIR"/wayland-[0-9]*; do
    if [ -S "$sock" ]; then
      export WAYLAND_DISPLAY="$(basename "$sock")"
      break
    fi
  done
fi

# The current worktree's target dir by default; an explicit override wins.
[ -n "${CARGO_TARGET_DIR:-}" ] || export CARGO_TARGET_DIR="$REPO_ROOT/target"

echo "dev-variant: name=$NAME context=$RUVOX_VARIANT_CONTEXT port=$PORT"
echo "dev-variant: profile=$PROFILE"
echo "dev-variant: data=$DATA_DIR"
echo "dev-variant: logs=$DATA_DIR/logs"
echo "dev-variant: config=$VARIANT_CONFIG"
echo "dev-variant: target=$CARGO_TARGET_DIR"

exec pnpm tauri dev --config "$VARIANT_CONFIG"
