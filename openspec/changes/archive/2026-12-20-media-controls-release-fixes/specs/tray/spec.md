## ADDED Requirements

### Requirement: Panic-free player teardown on close

On the main window's `CloseRequested`, the player SHALL be marked destroyed
under the same gate that serializes player commands before `tauri-plugin-mpv`
removes the instance from its map, so no command can reach the removed instance
even in a release build with `panic = "abort"`. Marking destroyed SHALL stop the
position emitter and media playback status while preserving the loaded entry id
used by the hidden-to-tray media-key reload path. Restoring the window or
pressing the media play/pause key SHALL recreate mpv through
`ensure_mpv_alive`.

#### Scenario: Close during playback with media keys enabled

- GIVEN an entry is playing, hide-to-tray is enabled and media keys are enabled
- WHEN the user closes the main window
- THEN the window hides and the process stays alive without panicking
- AND the position emitter stops polling mpv
- AND the media controls stop reporting `Playing`

#### Scenario: Restore after close during playback

- GIVEN the window was hidden by closing it while an entry was playing
- WHEN the user picks "Открыть окно" in the tray menu
- THEN mpv is recreated and playback commands work again

#### Scenario: Media key while hidden after close

- GIVEN the window was hidden by closing it while an entry was playing
- WHEN the headset play/pause key is pressed
- THEN mpv is recreated, the last entry is reloaded and playback starts
