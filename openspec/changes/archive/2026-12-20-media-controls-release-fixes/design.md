## Context

`tauri-plugin-mpv` registers its own `RunEvent` handler that destroys the mpv
instance for the `main` label on every `WindowEvent::CloseRequested`, even when
RuVox hides the window into the tray. The plugin's `Mpv::command` unwraps the
instance map, so a command arriving after removal panics; release builds use
`panic = "abort"`, and the existing `catch_unwind` in `Player` is therefore
useless there.

## Goals / Non-Goals

**Goals:**

- Make player teardown on close-to-tray race-free even with `panic = "abort"`.
- Keep the tray-hide media-key reload path working (last entry id survives).
- Report the real track duration and app identity to Windows SMTC.

**Non-Goals:**

- Forking or patching `tauri-plugin-mpv`.
- Changing the MPRIS backend or the media-key state machine.

## Decisions

### D1. Mark destroyed and remove the instance before the mpv plugin's close handler

Tauri calls plugin `on_event` hooks in registration order, before the app
`.run` callback. A small plugin registered before `tauri_plugin_mpv::init()`
calls `player.mark_destroyed()` on the main window's `CloseRequested`. The
plugin's own hook runs next, finds no instance in its map, and therefore
schedules no asynchronous destroy (which could otherwise remove the instance
under a concurrent command or re-init). The main run handler still hides the
window into the tray; `ensure_mpv_alive` recreates mpv on show or media key.

### D2. Serialize mark-destroyed with player commands

`Player` gains a mutex gate held around every mpv plugin call and around
`mark_destroyed` / `ensure_mpv_alive`. `mark_destroyed` waits for any in-flight
command to finish while the mpv instance still exists, flips `mpv_alive` to
false, and destroys the instance while still holding the gate. Mutating
playback commands (`play`, `resume`) hold the gate across the command and the
`is_playing = true` update, so teardown cannot race them into a stale
`Playing` state. Commands also check `app.mpv().instances` for the label before
calling the plugin and report a typed error if the instance is gone, instead of
relying on `catch_unwind` (which cannot catch an abort in release).
`ensure_mpv_alive` removes any stale instance before re-initialising.

`mark_destroyed` sets `is_playing = false` so the position emitter and media
controls stop reporting playback, but intentionally keeps `current_entry_id`:
the media-controls snapshot tracks `last_entry_id` from it, and the hidden-tray
Play key needs that id to reload the audio. `ensure_mpv_alive` still resets the
full player state and emits `playback_stopped`.

Rejected alternatives: holding the plugin's private instance map across calls
(deadlock), catching panics (release aborts), or changing the panic strategy.

### D3. SMTC ticks conversion

SMTC `TimeSpan` counts 100-nanosecond ticks; MPRIS and the snapshot use
microseconds. A pure helper converts `length_micros.max(0).saturating_mul(10)`
and is pinned by a platform-independent unit test.

### D4. Explicit AppUserModelID on Windows

The NSIS installer writes AUMID `com.ruvox.app` onto the Start Menu shortcut.
Before constructing the Tauri app (and therefore before any window), Windows
calls `SetCurrentProcessExplicitAppUserModelID("com.ruvox.app")`, so SMTC and
the flyout resolve the installed shortcut's name instead of `ruvox-tauri.exe`.
The constant is shared with the SMTC display metadata (`SetAppMediaId`).

## Risks / Trade-offs

- The close handler waits at most one in-flight mpv IPC timeout (2 s) in the
  worst case; normally it is sub-millisecond. Acceptable for a window close.
- `ensure_mpv_alive` can race with the plugin's scheduled destroy if the user
  restores from the tray immediately; commands then fail gracefully and the
  next show/media key re-creates mpv again.
