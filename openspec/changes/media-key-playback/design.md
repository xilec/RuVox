## Context

RuVox plays narration through an mpv subprocess wrapped by `Player<Wry>`,
exposed to the rest of the app as `Arc<dyn PlayerBackend>` in `AppState`.
Playback events (`playback_started`, `playback_paused`, `playback_stopped`,
`playback_position`, `playback_finished`) drive the React UI. Media buttons on
a headset do not arrive as window key events: on Linux the desktop environment
routes `XF86AudioPlay` to a registered MPRIS player over D-Bus, and on Windows
the system routes it to a System Media Transport Controls (SMTC) session.
RuVox registers with neither today. The window-scoped Space shortcut therefore
is not a substitute, and global key grabs would duplicate what the desktop
already does (and break on Wayland).

The config type is `UIConfig` in `src-tauri/src/storage/schema.rs`; it is
persisted as `config.json`, and unknown keys are ignored on load. No MPRIS,
D-Bus, SMTC or media-key code exists in the repository.

## Goals / Non-Goals

**Goals**

- Make the headset play/pause button control narration on Linux and Windows,
  including while the RuVox window is hidden to the tray.
- Reuse the existing player operations and events; do not fork playback state.
- Expose an opt-out setting with a shipped default of enabled, applied at
  runtime without restarting the app.
- Publish only the metadata needed by a media widget: title, length, track id.
- Keep the feature gated so Linux builds never compile Windows-only code and
  non-Linux builds never compile D-Bus code.

**Non-Goals**

- macOS media-command registration, global hotkeys, evdev/X11 grabs.
- Track-list navigation, artwork, lyrics/text excerpts, artist/album, URL.
- Changing window-scoped shortcuts, the player UI, or the TTS pipeline.

## Decisions

### D1. One media-controls module, two platform backends

`src-tauri/src/media_controls/` owns a platform facade plus `mpris.rs`
(`#[cfg(target_os = "linux")]`) and `smtc.rs`
(`#[cfg(target_os = "windows")]`). Other platforms compile a no-op backend.
Both backends share a pure `TrackSnapshot` type (title, length, track id,
playing, loaded flag), built from `PlayerBackend` queries and `StorageService`
lookups. They only forward OS controls to the task; no player handle is held
in the platform layer.
setting sends a start/stop command to that task.

Rejected: a `playwire` dependency. It would cover both platforms with one API,
but it adds a new crate, publishes extra metadata fields (album/artist/url),
and its 2.2 release breaks the app's Rust 1.90 MSRV. The direct approach uses
the versions already in `Cargo.lock` (`zbus` 5.17, `windows` 0.62.2) and keeps
the published fields under our control.

### D2. Follow the player instead of intercepting commands

The media task snapshots `PlayerBackend::current_entry_id/is_playing/
duration_sec/position_sec` on a 250 ms tick and publishes only when the
snapshot changes. It also receives every OS control through one channel
(MPRIS methods and SMTC `ButtonPressed` only send events), so play/pause and
the finished-state transition are handled in one place. When mpv was
destroyed by a hide-to-tray cycle or the file ended, Play calls
`ensure_mpv_alive()` and reloads the entry from `StorageService`, matching the
in-app `play_entry` path. A disappeared position after a previously observed
one marks the track stopped; this covers the EOF path, which never clears
`current_entry_id`.

### D3. Minimal, stable metadata

- `xesam:title` = `TextEntry.title`, falling back to
  `storage::title::derive_title(original_text)`, then to a generic label.
- `mpris:length` = `duration_sec × 1_000_000` rounded, as `i64`; absent when
  the duration is unknown, non-finite or non-positive.
- `mpris:trackid` = D-Bus object path `/org/ruvox/Track/<entry uuid with '-'
  replaced by '_'>`. Stable across runs and unique per queue entry.
- `PlaybackStatus` = `Playing` / `Paused` / `Stopped` from `is_playing` and
  whether a track is loaded. `CanGoNext`/`CanGoPrevious` stay false; no
  track list is published, so those buttons are not offered.

`SupportedMimeTypes` is `audio/ogg` and `audio/x-wav`; `DesktopEntry` is
`com.ruvox.app` so desktop shells resolve the icon. The bus name is
`org.mpris.MediaPlayer2.ruvox.instance<PID>` — the instance suffix avoids a
name clash between two running builds.

### D4. Media keys call the existing player operations

Linux MPRIS methods `Play`, `Pause`, `PlayPause` and `Stop`, and Windows SMTC
`ButtonPressed` for Play/Pause/Stop, only enqueue a control event. The task
calls `PlayerBackend::play/pause/resume/stop` (reloading the entry when it
finished or mpv was destroyed) and logs any failure. Once the event is queued
the D-Bus call returns success; it does not wait for the player. Other
SMTC/MPRIS controls are ignored (no track list, no volume scrubbing). Because
the player emits the existing events, the UI needs no changes.

Windows attaches SMTC to the main window with
`ISystemMediaTransportControlsInterop::GetForWindow(HWND)`; `GetForCurrentView`
is UWP-only and not usable here. The WinRT `ButtonPressed` handler only sends
the button into the media task's channel — it never touches Rust player state
on the OS thread. The Windows module is compiled only for `cfg(target_os =
"windows")`, using the `windows` crate features already required there.

### D5. Runtime toggle through `UIConfig`

Add `media_keys_enabled: bool` to `UIConfig` and `Option<bool>` to
`UIConfigPatch`, with `#[serde(default = "UIConfig::default_true")]` so older
configs keep the feature on. `update_config` decides from the patch itself:
`Some(true)` starts (idempotently, retrying a failed startup registration),
`Some(false)` stops, and an absent field does nothing. Startup reads the
config once.
Registration failures (no session bus, no window handle) are logged as
warnings and leave the app running — the setting stays as requested, so a
later settings save can retry.

### D6. Verification

Pure functions (title fallback, microseconds, track id, status mapping),
the stopped/active snapshot transition, the reload and missing-audio error
paths, the patch-to-command mapping, and config serde/default are unit-tested
on Linux.
A manual checklist covers real media keys: Ubuntu/GNOME `playerctl` plus
headset-style `XF86AudioPlay`, toggle off/on in Settings, and Windows SMTC
with the window unfocused. Windows runtime behaviour cannot be validated from
the Linux dev host.

## Risks / Trade-offs

- **No D-Bus session on a headless Linux runner** → registration is optional:
  log and continue; unit tests never open a bus.
- **zbus feature unification with `ashpd`** → add `tokio` explicitly; the
  executor is selected by the feature set, and the existing transitive use
  stays compatible; verify with a Linux `cargo check`.
- **Windows COM/apartment and HWND lifetime** → all SMTC calls are made in the
  media task; registration is torn down before the main window is destroyed;
  untested here, so the Windows manual pass stays a release gate.
- **250 ms polling** → one position IPC read and one in-memory title lookup
  per tick are cheap; the state is published only when its snapshot changes,
  and the EOF/tray transitions are caught without touching the player.
- **Metadata omissions** → only title/length/trackid are promised; no client
  can rely on artwork or track-list fields that are never published.

## Migration Plan

No data migration: existing `config.json` files deserialize with the default
enabled. Rollback is the Settings toggle (off) or reverting the branch; no
on-disk state is written by the media feature itself.

## Open Questions

- Windows AppUserModelID display name in the OS flyout needs a manual check on
  a real Windows build; `com.ruvox.app` matches `tauri.conf.json` and is the
  best available identifier without a registered Start Menu shortcut.
