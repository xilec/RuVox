## 1. Launcher

- [x] 1.1 Add `scripts/dev-variant.sh`: argument parsing (`<name>`,
  `--port N`), profile dirs, XDG redirects, `RUVOX_DATA_DIR`, `voices`
  symlink, seed of config/dictionary, generated Tauri config override.
- [x] 1.2 Allocate the Vite port through a per-user registry and lock the
  variant instance so one profile is never opened twice.
- [x] 1.3 Verify the launcher with stub `pnpm`/`vite`: port reuse, instance
  lock, cross-variant port collision, invalid names, generated config.

## 2. Backend marks

- [x] 2.1 Add `src-tauri/src/variant.rs`: sanitise `RUVOX_VARIANT`, derive
  `RuVox-<name>` log file name, parse `RUVOX_DISABLE_UPDATER`.
- [x] 2.2 Use the variant log file name in `logging_plugin` and log the
  variant on startup.
- [x] 2.3 Make `updater_supported` honour the opt-out through the testable
  `updater_supported_with_flags`; unit tests in `variant.rs` and
  `updater_tests.rs`.
- [x] 2.4 Mark the main window title (`RuVox — <name> · <branch>`) and the tray
  tooltip with the variant; the launcher passes `RUVOX_VARIANT_CONTEXT`.

## 3. Docs and spec

- [x] 3.1 `just dev-variant` recipe, `docs/development.md` section.
- [x] 3.2 OpenSpec deltas for `logging`, `auto-update` and `ui`.

## 4. Validation

- [x] 4.1 `cargo fmt`, `clippy`, Rust unit tests for `variant` and updater.
- [x] 4.2 Smoke-run one variant: separate profile, Vite port, WebKit cache,
  `RuVox-smoke.log` with the variant marker, `com.ruvox.app.dev.smoke`
  identifier; two variants side by side verified with stubs.
- [x] 4.3 Archive the change after the manual pass.