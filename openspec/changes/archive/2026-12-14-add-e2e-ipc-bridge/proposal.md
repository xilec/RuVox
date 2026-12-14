## Why

Browser-based checks currently replace `window.__TAURI_INTERNALS__` with a stub, so they cannot exercise the real backend: bundle downloads, files on disk and typed command errors are all faked. Tauri's WebKitGTK/WebView2 window does not expose CDP, and AT-SPI automation is too fragile for a repeatable pre-release gate. A test-only bridge to the real command handlers lets a CDP-driven browser exercise the genuine IPC layer.

## What Changes

- Add a Cargo feature `e2e-bridge`, off by default, that builds a localhost HTTP endpoint forwarding named commands and typed arguments to the real Tauri command handlers.
- Gate the endpoint at runtime with `RUVOX_E2E_BRIDGE_PORT`; without both the feature and the env flag, no listener and no bridge code is reachable.
- Add `RUVOX_DATA_DIR` as a test-only override of the app data root so each E2E run can use an isolated directory. Default behavior is unchanged when unset.
- Add an E2E runner with a CDP client, a channel fixture server, step screenshots, `manifest.json` and DOM layout metrics.

## Capabilities

### New Capabilities

- `e2e-harness`: test-only bridge, data isolation and screenshot artifacts used by the pre-release E2E suite.

### Modified Capabilities

None.

## Non-goals

- Changing the production Tauri command set or its wire format.
- Enabling the bridge in release builds or by default in development.
- Downloading real model bundles from GitHub during E2E runs.
- Adding strict pixel-diff as a release gate.

## Impact

- `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, data-root resolution, a new gated bridge module and its tests.
- New `e2e/` runner and fixture scripts; CI artifact upload and gallery are added later by the epic, not by this change.
