## Why

The Windows 10 VM pass over the v0.8.0 release found three regressions in the
new media-key feature:

- closing the window into the tray with media keys enabled aborts the process:
  `tauri-plugin-mpv` destroys the mpv instance on `CloseRequested` while the
  media-controls poll task still calls into the plugin, and its `unwrap()` on
  the removed instance kills the release binary (`panic = "abort"`);
- the SMTC timeline duration is ten times too short because microseconds are
  passed as 100-nanosecond ticks;
- the Windows media flyout names the app `ruvox-tauri.exe` because the process
  does not set an explicit AppUserModelID matching the installer shortcut.

## What Changes

- Serialize mpv lifetime changes with player commands and mark the player
  destroyed synchronously on the main window's `CloseRequested` before the mpv
  plugin removes the instance; commands also check the plugin's instance map
  before calling it, and mark-destroyed stops playback reporting without
  dropping the last entry id needed to reload from the tray.
- Convert SMTC timeline values from microseconds to 100-nanosecond ticks.
- Set the process AppUserModelID to `com.ruvox.app` before any window is created
  on Windows.
- Archive the fixes and rebuild the unpublished v0.8.0 release.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `media-controls`: SMTC timeline conversion, non-Playing status after mpv is
  destroyed, and Windows media session identity.
- `playback`: player commands check the mpv instance before calling the plugin.
- `tray`: panic-free mpv teardown on close-to-tray with media keys enabled.

## Impact

- `src-tauri/src/player/mod.rs`, `src-tauri/src/lib.rs`,
  `src-tauri/src/media_controls/mod.rs`, `src-tauri/src/media_controls/smtc.rs`,
  and `src-tauri/Cargo.toml` (Windows `Win32_UI_Shell` feature).
- `CHANGELOG.md` entries under the unreleased 0.8.0 section.
- No UI changes; no storage migration.

## Non-goals

- Changing media-key semantics, MPRIS behavior, or the Settings toggle.
- Automating the VM checklist (tracked separately in #502).
- Adding artwork, seek support, or MPRIS/Windows behavior beyond the fixes.
