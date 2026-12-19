## Why

RuVox reacts to the play/pause button on a headset only while its own window
has focus. The media button is routed by the desktop environment (Linux) or
the system media session (Windows) to a registered media player, and RuVox
registers none, so the button does nothing in the common case — including
while the window is hidden to the tray.

## What Changes

- Register RuVox as a system media player on Linux (`org.mpris.MediaPlayer2`
  over D-Bus) and Windows (System Media Transport Controls). The media keys
  SHALL call the same player operations as the in-app controls, so the
  existing Tauri events and UI state are unchanged.
- Publish minimal track metadata: title from `TextEntry.title`, duration from
  `duration_sec` (microseconds on MPRIS), and a stable track id from the
  entry id. No cover art, text excerpt, artist or album is published.
- Add an opt-out setting `media_keys_enabled`, default **true**. Turning it
  off SHALL unregister/disable the system media player without affecting
  window-scoped hotkeys or manual playback controls.
- The feature explicitly covers Linux and Windows. macOS is not implemented;
  platform-independent code stays usable there.

## Capabilities

### New Capabilities

- `media-controls`: system media-player registration, media-key actions,
  playback status and minimal track metadata on Linux and Windows.

### Modified Capabilities

- `ipc-commands`: `update_config(patch)` accepts `media_keys_enabled`.
- `ui`: Settings exposes the media-keys toggle; the user guide documents it.
- `storage`: persisted `UIConfig` carries `media_keys_enabled` with a default
  of `true` for configs written before the field existed.

## Non-goals

- Global desktop hotkeys, evdev/X11 key grabs, or a replacement for the
  existing window-scoped Space/Arrow shortcuts.
- macOS media-command registration.
- Rich metadata (artwork, lyrics/text excerpt, album, artist, URL), position
  reporting or track-list navigation (previous/next).
- Changes to the text normalization pipeline or TTS engines.

## Impact

- New backend module for media controls, with a pure metadata layer and
- New backend module with a shared metadata layer and platform-specific backends: `zbus` (Linux MPRIS, version already in `Cargo.lock`) and `windows` 0.62.2 SMTC (Windows, version already in `Cargo.lock`).
- `UIConfig` / `UIConfigPatch` and `update_config` apply the toggle at runtime.
- Frontend config type, Settings form/sections, and ru/en UI strings.
- `docs/user-guide.md`, `CHANGELOG.md`, and the OpenSpec specs above.
