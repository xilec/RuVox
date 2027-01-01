## Why

Several manual test builds (agents, features, experiments) often need to run at
the same time. Without isolation they fight over the same data profile, the
same Vite port and the same Tauri identity, and their logs and app versions are
indistinguishable. A development variant gives each run its own profile, port
and identity while the normal `pnpm tauri dev` run is unchanged.

## What Changes

- `scripts/dev-variant.sh <name> [--port N]` (also `just dev-variant <name>`)
  starts a dev variant with:
  - `RUVOX_DATA_DIR` under `tmp/dev-variants/<name>/data` and its own XDG
    data/config/state/cache roots (WebKit cache included);
  - a `data/voices` symlink to the main profile's model bundles;
  - a generated Tauri config override with a dedicated Vite `devUrl` /
    `beforeDevCommand` port, the identifier `com.ruvox.app.dev.<name>` and
    the version `<base>-dev.<name>`;
  - `RUVOX_VARIANT=<name>`, `RUVOX_VARIANT_CONTEXT=<branch>`,
    `RUVOX_DISABLE_UPDATER=1`;
  - a per-user port registry so concurrent variants (even from different
    worktrees) never pick the same port, and an instance lock so one variant
    profile is never opened twice.
- Backend: `RUVOX_VARIANT` names the rotated log file `RuVox-<name>` and
  marks the main window title `RuVox — <name> · <branch>` (and the tray
  tooltip); `RUVOX_DISABLE_UPDATER` (any non-empty value except `0`) turns the
  self-updater off, so a variant never replaces itself with a release build.
- `docs/development.md` documents the whole flow.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `logging`: the log file name is `RuVox-<variant>` when `RUVOX_VARIANT`
  is set.
- `auto-update`: `RUVOX_DISABLE_UPDATER` disables the updater regardless of
  the install format.
- `ui`: the main window title carries the dev-variant marker when
  `RUVOX_VARIANT` is set.
- `tray`: the tray tooltip appends ` [<variant>]` for a dev variant.

## Impact

- `src-tauri/src/variant.rs` — variant name sanitising, window title, log
  file name and updater opt-out.
- `src-tauri/src/lib.rs` — log target file name, variant startup log line,
  main-window title.
- `src-tauri/src/tray/mod.rs` — variant marker in the tray tooltip.
- `src-tauri/src/commands/mod.rs` — `updater_supported` honours the opt-out.
- `scripts/dev-variant.sh`, `justfile`, `docs/development.md`.
- No frontend, storage, IPC shape or TTS changes.

## Non-goals

- Badges inside the UI, custom icons or colors — the window title and tray
  tooltip carry the variant name and branch, the profile path and Settings
  version stay the other identifiers.
- Changing the normal `pnpm tauri dev` run or the production build.
- Isolating the cargo target directory by default: variants in one worktree
  share its `target`; `CARGO_TARGET_DIR` can still be set explicitly.