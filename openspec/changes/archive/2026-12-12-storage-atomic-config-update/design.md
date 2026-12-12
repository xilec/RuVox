## Context

`StorageService::load_config` reads `config.json` from disk and
`StorageService::save_config` writes it atomically (`config.json.tmp` +
rename). Neither takes a lock: each is correct on its own, and a reader always
sees a complete file. What is not protected is the *pair* — a caller that
derives a new config from the stored one (`update_config` with a patch,
`set_speed` with a rate) loads the file, mutates the snapshot, and writes the
whole snapshot back. A concurrent caller that saved in between is silently
reverted, because the later save carries a file image from before that save.

The traffic pattern makes this reachable: the reading-scale stepper in the
reader issues one `update_config` per click, the Settings dialog saves several
fields at once, and `set_speed` runs from the player controls.

## Decision

Serialise the read-modify-write cycle inside `StorageService`:

- `update_config_with(mutate) -> Result<UIConfig>` holds a
  `parking_lot::Mutex<()>` for the whole cycle — `load_config`, `mutate`,
  `write_config` — and returns the config it persisted.
- `save_config` takes the same mutex and delegates to a private `write_config`.
  A full-config save stays available for writers that own every field (startup
  migration, tests), but it can no longer interleave with a cycle.
- `update_config_with` calls the private `write_config`, not `save_config`, so
  it does not re-enter the non-reentrant mutex.

`update_config` keeps its ordering: compute the target engine (the patch's
engine or the stored one), await `engine_switcher.apply_config`, then persist
the patch through `update_config_with`. The switch is the only fallible step
and stays ahead of the write, so a failed switch leaves the stored config
untouched. The tray rollback becomes a second `update_config_with` that reverts
just `hide_to_tray_on_close`, so a concurrent patch to another field is not
rolled back with the flag.

`load_config` does not take the lock: writes are atomic at the file level, so a
reader sees either the previous or the next complete file.

## Alternatives considered

- **Hold the storage lock across the engine switch** (`await` inside the
  critical section). Rejected twice over: `parking_lot` guards are `!Send`, so
  the future would stop being `Send` and the caching `tauri::command` macro
  would reject it; and an engine build can take seconds, during which every
  config read/write would block on something that is not part of the
  invariant.
- **A `tokio::sync::Mutex` in `AppState` around the whole command.** Rejected:
  it would serialise the engine switch as well (long, fallible, unrelated to
  the lost-update invariant), and it would leave `set_speed` — a sync path with
  no access to the async lock — unprotected unless a second, storage-level lock
  is added anyway. Two locks for one invariant.
- **Keep the config cached in memory under a lock and flush on write.**
  Rejected as a larger change: every reader (`get_config`, startup, tray
  gate) would have to go through the cache, and the on-disk file would cease to
  be the source of truth for a single-writer app.
- **Optimistic versioning (a version counter in `config.json`, retry on
  mismatch).** Rejected: the writers are in one process and all reachable
  through `StorageService`; a mutex is simpler and has no retry loop or schema
  change.
- **A file lock for cross-process safety.** Rejected as out of scope: RuVox
  runs one instance (see the single-instance assumption in `lib.rs`).

## Risks

- A caller that saves a whole config it built from an earlier `load_config`
  still loses concurrent fields. `save_config` keeps its signature and its
  doc comment now says to prefer `update_config_with` for derived values; the
  remaining whole-file writers are startup migration and tests.
- Holding a mutex while writing a small JSON file adds a few hundred
  microseconds of contention; the writers are user-driven, so this is
  negligible.
