## Context

A dev variant is a second (third, ...) instance of `pnpm tauri dev` started
for manual testing. The app already resolves all per-user state through
`crate::paths` (including the `RUVOX_DATA_DIR` override used by E2E), reads
its dev URL and identifier from the Tauri config, and can be overridden per
launch with `tauri dev --config <file>`. The launcher builds on those three
existing seams instead of adding a runtime profile switch.

## Goals / Non-Goals

**Goals:**

- Two variants, and a variant plus the normal dev run, coexist without sharing
  history, WebKit cache, Vite port or log file.
- Each variant is identifiable in Settings (version suffix) and in its profile
  path and logs.
- The normal `pnpm tauri dev` and production builds are unchanged.

**Non-Goals:**

- Window-level visual marking (title/badge/icons).
- Per-variant cargo target dirs by default (shared `target` keeps rebuilds
  incremental; `CARGO_TARGET_DIR` remains an explicit override).
- Bundling model weights separately: `data/voices` links to the main profile.

## Decisions

### Isolate through existing environment seams

`RUVOX_DATA_DIR` already redirects config, history, audio, logs and previews;
XDG roots redirect the WebKit cache; the Tauri config override redirects
`devUrl` and the identifier. No backend switch is added for the profile itself,
so isolation behaves exactly like the E2E harness does today.

### Mark the backend run through `RUVOX_VARIANT`

The launcher exports `RUVOX_VARIANT=<name>`. The backend sanitises it
(`[A-Za-z0-9._-]`, at most 40 chars) and uses it only for the rotated log file
name (`RuVox-<name>`) and a startup info line. The version in Settings comes
from the Tauri config override (`<base>-dev.<name>`), so no extra IPC command
is needed.

### Port allocation is global per user

Variant profiles are per worktree, but ports are machine-wide. The launcher
keeps one lock file per claimed port under
`${XDG_RUNTIME_DIR:-/tmp}/ruvox-dev-variants-<uid>/`, held for the lifetime of
the dev process, and allocates under a short global lock. A variant reuses its
last port if it is still free.

### Updater opt-out

`RUVOX_DISABLE_UPDATER=1` makes `updater_supported` return `false` on every
platform, so a variant never checks for or installs a release. The platform
verdict stays in `updater_supported_with`, unchanged and testable.

### Rejected alternatives

- Separate `identifier` only: still collides on data root, port and cache.
- Copying the whole profile: duplicating model bundles (hundreds of MB) is
  wasteful; a symlink to `voices` is enough and writable data stays private.
- Window title suffix: dropped as out of scope (visual marking), the profile
  path and Settings version already identify a variant.