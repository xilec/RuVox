# Tasks: Serialized config updates

## Implementation

- [x] `src-tauri/src/storage/service.rs` — add `config_update_lock: Mutex<()>` to `StorageService`; add `update_config_with<F: FnOnce(&mut UIConfig)>(&self, mutate: F) -> Result<UIConfig>` that loads, mutates and persists under the lock and returns the persisted config; add the private `write_config` used by both.

- [x] `src-tauri/src/storage/service.rs` — `save_config` takes the same lock and delegates to `write_config`; document that a whole-config save replaces every field and that derived values go through `update_config_with`.

- [x] `src-tauri/src/commands/mod.rs` `update_config` — keep the engine switch ahead of the persist (target engine = `patch.engine` or the stored engine, `piper` skipped as today); persist through `update_config_with(|cfg| apply_config_patch(cfg, patch))`; keep the post-save dictionary rebuild, pipeline text settings and tray handling.

- [x] `src-tauri/src/commands/mod.rs` `update_config` — tray rollback reverts only `hide_to_tray_on_close` through `update_config_with` instead of re-saving the whole pre-patch snapshot.

- [x] `src-tauri/src/commands/mod.rs` `set_speed` — persist `speech_rate` through `update_config_with`, keeping the best-effort warn on failure.

## Tests

- [x] `src-tauri/src/storage/service.rs` — lost-update unit test: writer A stalls inside its mutation holding the lock, writer B updates another field meanwhile; A's change is visible to B, both fields are in the file afterwards, and `update_config_with` returns the persisted config.

- [x] Existing command tests stay green: engine-switch failure leaves the previous config, legacy `piper` config keeps its value when another field saves, `set_speed` persists, tray rollback.

## Validation

- [x] `nix develop -c cargo test --manifest-path src-tauri/Cargo.toml` green for `storage` + `commands`.
- [x] `nix develop -c cargo clippy --workspace --all-targets --no-deps -- -D warnings` and `cargo fmt --all -- --check` green.
- [x] `nix develop -c pnpm dlx @fission-ai/openspec@1.6.0 validate storage-atomic-config-update --strict` green.
