## Why

`update_config` (`src-tauri/src/commands/mod.rs`) loads the whole `UIConfig`,
applies the patch, awaits the engine switch, and then saves the whole file;
`set_speed` does the same for a single field. Both are read-modify-write cycles
whose two halves are separate filesystem operations. Two writers that overlap —
the reading-scale stepper firing two calls, a Settings save, a theme toggle,
`set_speed` — each build their new file from a snapshot taken before the other
one landed, so the later save silently reverts the other writer's field. The
loss is invisible until the next start, when `config.json` no longer carries a
setting the UI had applied.

The reading-scale stepper (PR #364) makes bursts of `update_config` easy to
trigger, so the window is no longer theoretical. This is issue #365, found in
the review of PR #364 and deferred there as pre-existing and config-wide.

## What Changes

- Add `StorageService::update_config_with(mutate) -> Result<UIConfig>`: load the
  current config, apply the mutation, and persist — all under one config write
  lock — returning the persisted config.
- `StorageService::save_config` takes the same lock, so a full-config save can
  never interleave with a read-modify-write cycle.
- Route `update_config` through it. The engine switch still runs *before*
  persistence (a failed switch must leave the stored config untouched), is
  performed only for a patch that names an engine, and is serialized with its
  persist by a new `AppState::engine_switch_lock`; the tray-failure rollback
  reverts only `hide_to_tray_on_close` through the same operation instead of
  re-saving a whole stale snapshot.
- Route `set_speed` through it.
- Add a lost-update unit test: a writer stalled inside its mutation blocks a
  second update, the second update sees the first one's change, and both fields
  survive in the file.

## Non-goals

- No change to the `config.json` schema, the `UIConfigPatch` shape, or the IPC
  contract.
- No change to non-racy behavior: patch application and canonicalization, the
  engine-switch-before-save order, the tray rollback contract, and the
  best-effort `set_speed` persistence stay as they are.
- No cross-process lock: a second RuVox instance writing the same `config.json`
  stays out of scope (single-instance assumption).
- No serialization of engine rebuilds triggered outside `update_config`
  (`reload_teratts` after a RUAccent change, bundle installs, the startup build):
  they keep the switcher's existing last-write-wins behavior.
- No reconciliation of a saved engine the build cannot activate: a patch that
  does not name an engine leaves the stored value alone instead of re-applying
  it.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `storage`: add a requirement that config updates are serialized
  read-modify-write cycles, so concurrent writers cannot lose each other's
  fields.

## Impact

- `src-tauri/src/storage/service.rs`: new `config_update_lock` field,
  `update_config_with`, private `write_config`; `save_config` takes the lock.
- `src-tauri/src/commands/mod.rs`: `update_config` and `set_speed` rework their
  persistence step; signatures and the `UIConfigPatch` contract are unchanged.
- `src-tauri/src/state.rs` and its two construction sites: new
  `engine_switch_lock` serializing an engine switch with its persist.
- No new dependencies, no schema, IPC, or frontend change.
